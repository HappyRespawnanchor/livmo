package com.livmo.app.viewmodel

import android.Manifest
import android.app.Application
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import androidx.core.content.ContextCompat
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.livmo.app.data.AppLanguage
import com.livmo.app.data.AppPreferences
import com.livmo.app.data.TargetFormat
import com.livmo.app.data.ThemeMode
import com.livmo.app.media.AndroidMediaTranscoder
import com.livmo.app.media.GalleryIndexCache
import com.livmo.app.media.GalleryIndexSnapshot
import com.livmo.app.media.GalleryScanner
import com.livmo.app.media.GalleryStorage
import com.livmo.app.media.ScannedDynamicMedia
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.sync.withPermit
import java.util.Collections
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicLong
import uniffi.livmo_ffi.FfiConvertMode
import uniffi.livmo_ffi.FfiInspectReport
import uniffi.livmo_ffi.FfiMediaKind
import uniffi.livmo_ffi.convertLiveToMotion
import uniffi.livmo_ffi.convertMotionToLive
import uniffi.livmo_ffi.convertToHuaweiLive
import uniffi.livmo_ffi.convertToVivoLive
import uniffi.livmo_ffi.findLivePhotoPair
import uniffi.livmo_ffi.inspectFile
import java.io.File
import java.util.Locale
import java.util.UUID

enum class TaskStatus {
    Ready,
    Converting,
    Done,
    Failed,
    Skipped,
}

enum class AppTab {
    Gallery,
    Import,
}

enum class GalleryFilter {
    All,
    LiveOnly,
    GoogleMotion,
    HuaweiLive,
    VivoLive,
}

data class MediaTaskItem(
    val id: String = UUID.randomUUID().toString(),
    val contentUri: Uri? = null,
    val inputPath: String,
    val displayName: String,
    val report: FfiInspectReport,
    val pairedVideoPath: String? = null,
    val pairedVideoUri: Uri? = null,
    val vivoPairId: String? = null,
    val status: TaskStatus = TaskStatus.Ready,
    val outputFiles: List<String> = emptyList(),
    val savedGalleryUris: List<Uri> = emptyList(),
    val message: String? = null,
    val selected: Boolean = true,
) {
    val isConvertible: Boolean
        get() = report.kind == FfiMediaKind.MOTION_PHOTO ||
            ((report.kind == FfiMediaKind.LIVE_PHOTO_IMAGE || report.kind == FfiMediaKind.STILL_IMAGE) &&
                (pairedVideoPath != null || pairedVideoUri != null))

    val isMotionPhoto: Boolean
        get() = report.kind == FfiMediaKind.MOTION_PHOTO

    val isHuaweiLive: Boolean
        get() = report.kind == FfiMediaKind.MOTION_PHOTO && report.motionVersion == "huawei_live"

    val isNewVivoLive: Boolean
        get() = report.kind == FfiMediaKind.MOTION_PHOTO && report.motionVersion == "vivo_live"

    val isVivoLivePair: Boolean
        get() = !isMotionPhoto &&
            (report.motionVersion == "vivo_live" ||
                pairedVideoPath?.lowercase(Locale.ROOT)?.endsWith(".mp4") == true) &&
            (pairedVideoPath != null || pairedVideoUri != null)

    val isVivoLive: Boolean
        get() = isNewVivoLive || isVivoLivePair

    val isGoogleMotion: Boolean
        get() = report.kind == FfiMediaKind.MOTION_PHOTO && !isHuaweiLive && !isVivoLive

    val isLivePhoto: Boolean
        get() = (report.kind == FfiMediaKind.LIVE_PHOTO_IMAGE || report.kind == FfiMediaKind.STILL_IMAGE) &&
            !isVivoLivePair &&
            (pairedVideoPath != null || pairedVideoUri != null)

    fun alreadyMatchesTarget(target: TargetFormat): Boolean = when (target) {
        TargetFormat.Auto -> false
        TargetFormat.LivePhoto -> isLivePhoto && !isMotionPhoto &&
            pairedVideoPath?.lowercase(Locale.ROOT)?.endsWith(".mp4") != true
        TargetFormat.MotionPhoto -> isGoogleMotion && report.imageFormat == "jpeg"
        TargetFormat.HuaweiLive -> isHuaweiLive
        TargetFormat.VivoLive -> isNewVivoLive
    }
}

fun isVivoDevice(
    manufacturer: String = Build.MANUFACTURER.orEmpty(),
    brand: String = Build.BRAND.orEmpty(),
): Boolean {
    val m = manufacturer.lowercase(Locale.ROOT)
    val b = brand.lowercase(Locale.ROOT)
    return m.contains("vivo") || b.contains("vivo") || m.contains("iqoo") || b.contains("iqoo")
}

fun resolveTargetFormat(
    selectedTarget: TargetFormat,
    item: MediaTaskItem,
    vivoDevice: Boolean = isVivoDevice(),
): TargetFormat {
    if (selectedTarget != TargetFormat.Auto) return selectedTarget
    return if (vivoDevice) {
        if (item.isNewVivoLive) TargetFormat.LivePhoto else TargetFormat.VivoLive
    } else {
        if (item.isGoogleMotion) TargetFormat.LivePhoto else TargetFormat.MotionPhoto
    }
}

data class LivmoUiState(
    val activeTab: AppTab = AppTab.Gallery,
    val hasGalleryPermission: Boolean = false,
    val isPartialGalleryPermission: Boolean = false,
    val permissionDeniedOnce: Boolean = false,
    val isScanningGallery: Boolean = false,
    val isRefreshingGallery: Boolean = false,
    val scanProgressText: String? = null,
    val galleryFilter: GalleryFilter = GalleryFilter.All,
    val isGallerySelectionMode: Boolean = false,
    val galleryItems: List<MediaTaskItem> = emptyList(),
    val importItems: List<MediaTaskItem> = emptyList(),
    val recentGalleryOutputs: List<String> = emptyList(),
    val selectedItemId: String? = null,
    val compatMode: Boolean = true,
    val autoSaveToGallery: Boolean = true,
    val targetFormat: TargetFormat = TargetFormat.Auto,
    val themeMode: ThemeMode = ThemeMode.System,
    val dynamicColor: Boolean = false,
    val appLanguage: AppLanguage = AppLanguage.System,
    val cacheSizeBytes: Long = 0L,
    val settingsMessage: String? = null,
    val isProcessing: Boolean = false,
    val convertDone: Int = 0,
    val convertTotal: Int = 0,
    val statusBanner: String? = null,
    val statusBannerIsError: Boolean = false,
    val lastFailedIds: List<String> = emptyList(),
    val lastFailedIsGallery: Boolean = true,
    val lastConvertedOriginalUris: List<Uri> = emptyList(),
) {
    val currentList: List<MediaTaskItem>
        get() = when (activeTab) {
            AppTab.Gallery -> when (galleryFilter) {
                GalleryFilter.All -> galleryItems
                GalleryFilter.LiveOnly -> galleryItems.filter { it.isLivePhoto }
                GalleryFilter.GoogleMotion -> galleryItems.filter { it.isGoogleMotion }
                GalleryFilter.HuaweiLive -> galleryItems.filter { it.isHuaweiLive }
                GalleryFilter.VivoLive -> galleryItems.filter { it.isVivoLive }
            }
            AppTab.Import -> importItems
        }

    val selectedItem: MediaTaskItem?
        get() = selectedItemId?.let { id -> currentList.firstOrNull { it.id == id } }
}

class LivmoViewModel(application: Application) : AndroidViewModel(application) {

    private val _uiState = MutableStateFlow(
        LivmoUiState(
            hasGalleryPermission = checkGalleryPermission(application),
            isPartialGalleryPermission = isPartialGalleryPermission(application),
            compatMode = AppPreferences.isCompatMode(application),
            autoSaveToGallery = AppPreferences.isAutoSaveToGallery(application),
            targetFormat = AppPreferences.getTargetFormat(application),
            themeMode = AppPreferences.getThemeMode(application),
            dynamicColor = AppPreferences.isDynamicColor(application),
            appLanguage = AppPreferences.getAppLanguage(application),
        )
    )
    val uiState: StateFlow<LivmoUiState> = _uiState.asStateFlow()

    private val isZh: Boolean
        get() = when (_uiState.value.appLanguage) {
            AppLanguage.System -> Locale.getDefault().language.startsWith("zh")
            AppLanguage.Zh -> true
            AppLanguage.En -> false
        }

    private val workRoot: File by lazy {
        File(getApplication<Application>().cacheDir, "livmo_work").apply { mkdirs() }
    }
    private val transcoder by lazy {
        AndroidMediaTranscoder(File(workRoot, "transcode").apply { mkdirs() })
    }
    private var cachedSnapshot: GalleryIndexSnapshot = GalleryIndexSnapshot()
    private var galleryScanJob: Job? = null
    private var conversionJob: Job? = null
    private val conversionToken = AtomicLong(0L)
    private val activeWorkDirs = Collections.synchronizedSet(mutableSetOf<String>())
    private val importMutex = Mutex()

    init {
        viewModelScope.launch(Dispatchers.IO) {
            cleanupStaleWorkDirs()
        }
        if (_uiState.value.hasGalleryPermission) {
            scanGallery(isUserRefresh = false)
        }
    }

    private fun cleanupStaleWorkDirs() {
        val cutoff = System.currentTimeMillis() - 24L * 60 * 60 * 1000L
        workRoot.listFiles()?.forEach { child ->
            if (child.isDirectory && child.name == "preview_cache") {
                child.listFiles()?.forEach { cachedFile ->
                    if (cachedFile.lastModified() < cutoff) {
                        cachedFile.deleteRecursively()
                    }
                }
            } else if (child.isDirectory &&
                (child.name.startsWith("import_") ||
                    child.name.startsWith("out_") ||
                    child.name.startsWith("convert_tmp_")) &&
                child.lastModified() < cutoff
            ) {
                child.deleteRecursively()
            }
        }
        // Clean up legacy preview cache files left directly in cacheDir by older builds
        getApplication<Application>().cacheDir.listFiles()?.forEach { child ->
            if (child.isFile && (child.name.startsWith("preview_v3_") || child.name.startsWith("preview_src_"))) {
                child.delete()
            }
        }
    }

    fun setTab(tab: AppTab) {
        _uiState.update {
            it.copy(
                activeTab = tab,
                statusBanner = null,
                statusBannerIsError = false,
                lastFailedIds = emptyList(),
                lastConvertedOriginalUris = emptyList(),
            )
        }
    }

    fun dismissStatusBanner() {
        _uiState.update {
            it.copy(
                statusBanner = null,
                statusBannerIsError = false,
                lastFailedIds = emptyList(),
                lastConvertedOriginalUris = emptyList(),
            )
        }
    }

    fun onOriginalsDeleted(count: Int) {
        _uiState.update {
            it.copy(
                lastConvertedOriginalUris = emptyList(),
                statusBanner = if (isZh) "已清理 $count 项原图资源" else "Deleted $count original item(s)",
                statusBannerIsError = false,
            )
        }
        if (_uiState.value.hasGalleryPermission) {
            scanGallery(isUserRefresh = false)
        }
    }

    fun handleSharedUris(uris: List<Uri>) {
        if (uris.isEmpty()) return
        _uiState.update {
            it.copy(
                activeTab = AppTab.Import,
                statusBanner = if (isZh) {
                    "已从系统分享导入 ${uris.size} 个文件"
                } else {
                    "Imported ${uris.size} shared file(s)"
                }
            )
        }
        importUris(uris)
    }

    fun setGalleryFilter(filter: GalleryFilter) {
        _uiState.update { it.copy(galleryFilter = filter) }
    }

    fun setTargetFormat(format: TargetFormat) {
        AppPreferences.setTargetFormat(getApplication(), format)
        _uiState.update { it.copy(targetFormat = format) }
    }

    fun selectItem(id: String?) {
        _uiState.update { it.copy(selectedItemId = id) }
    }

    fun setGallerySelectionMode(enabled: Boolean) {
        _uiState.update { state ->
            state.copy(
                isGallerySelectionMode = enabled,
                selectedItemId = if (enabled) state.selectedItemId else null,
                galleryItems = if (enabled) state.galleryItems else state.galleryItems.map { it.copy(selected = false) },
            )
        }
    }

    fun toggleGallerySelection(id: String) {
        _uiState.update { state ->
            state.copy(
                galleryItems = state.galleryItems.map {
                    if (it.id == id) it.copy(selected = !it.selected) else it
                }
            )
        }
    }

    fun applyGalleryRangeSelection(
        visibleIds: List<String>,
        anchorId: String,
        currentId: String,
        targetSelected: Boolean,
        baseline: Map<String, Boolean>,
    ) {
        val aIdx = visibleIds.indexOf(anchorId)
        val cIdx = visibleIds.indexOf(currentId)
        if (aIdx < 0 || cIdx < 0) return
        val rangeIds = visibleIds.subList(minOf(aIdx, cIdx), maxOf(aIdx, cIdx) + 1).toSet()
        _uiState.update { state ->
            state.copy(
                galleryItems = state.galleryItems.map { item ->
                    when {
                        item.id in rangeIds && item.isConvertible -> item.copy(selected = targetSelected)
                        item.id in baseline -> item.copy(selected = baseline.getValue(item.id))
                        else -> item
                    }
                }
            )
        }
    }

    fun setGalleryItemSelected(id: String, selected: Boolean) {
        _uiState.update { state ->
            state.copy(
                galleryItems = state.galleryItems.map { item ->
                    if (item.id == id && item.isConvertible && item.selected != selected) {
                        item.copy(selected = selected)
                    } else {
                        item
                    }
                }
            )
        }
    }

    fun toggleSelectAllCurrentGallery() {
        _uiState.update { state ->
            val visible = state.currentList.filter { it.isConvertible }
            if (visible.isEmpty()) return@update state
            val preferred = visible.filter { !it.alreadyMatchesTarget(state.targetFormat) }
            val pool = preferred.ifEmpty { visible }
            val poolIds = pool.map { it.id }.toSet()
            val allSelected = state.galleryItems
                .filter { it.id in poolIds }
                .all { it.selected }
            if (allSelected) {
                val visibleIds = visible.map { it.id }.toSet()
                state.copy(
                    galleryItems = state.galleryItems.map { item ->
                        if (item.id in visibleIds) item.copy(selected = false) else item
                    }
                )
            } else {
                state.copy(
                    galleryItems = state.galleryItems.map { item ->
                        if (item.id in poolIds) item.copy(selected = true) else item
                    }
                )
            }
        }
    }

    fun setAllGallerySelected(selected: Boolean) {
        _uiState.update { state ->
            state.copy(
                galleryItems = state.galleryItems.map { it.copy(selected = selected) }
            )
        }
    }

    fun setCompatMode(enabled: Boolean) {
        AppPreferences.setCompatMode(getApplication(), enabled)
        _uiState.update { it.copy(compatMode = enabled) }
    }

    fun setAutoSaveToGallery(enabled: Boolean) {
        AppPreferences.setAutoSaveToGallery(getApplication(), enabled)
        _uiState.update { it.copy(autoSaveToGallery = enabled) }
    }

    fun setThemeMode(mode: ThemeMode) {
        AppPreferences.setThemeMode(getApplication(), mode)
        _uiState.update { it.copy(themeMode = mode) }
    }

    fun setDynamicColor(enabled: Boolean) {
        AppPreferences.setDynamicColor(getApplication(), enabled)
        _uiState.update { it.copy(dynamicColor = enabled) }
    }

    fun setAppLanguage(language: AppLanguage) {
        AppPreferences.setAppLanguage(getApplication(), language)
        _uiState.update { it.copy(appLanguage = language) }
    }

    fun clearSettingsMessage() {
        _uiState.update { it.copy(settingsMessage = null) }
    }

    fun refreshCacheSize() {
        viewModelScope.launch(Dispatchers.IO) {
            val bytes = calculateWorkCacheBytes()
            _uiState.update { it.copy(cacheSizeBytes = bytes) }
        }
    }

    fun clearAppCache() {
        viewModelScope.launch(Dispatchers.IO) {
            val snapshot = _uiState.value
            if (snapshot.isProcessing || snapshot.isScanningGallery) {
                _uiState.update {
                    it.copy(
                        settingsMessage = if (isZh) {
                            "请等待当前扫描或转换完成后再清理缓存"
                        } else {
                            "Wait for scan or conversion to finish before clearing cache"
                        },
                    )
                }
                return@launch
            }
            val activePaths = buildSet {
                snapshot.importItems.forEach { item ->
                    if (item.inputPath.isNotEmpty()) add(item.inputPath)
                    item.pairedVideoPath?.let(::add)
                    addAll(item.outputFiles)
                }
                snapshot.galleryItems.forEach { item ->
                    addAll(item.outputFiles)
                }
                addAll(snapshot.recentGalleryOutputs)
            }
            val protectedDirs = activeWorkDirs.toSet()
            workRoot.listFiles()?.forEach { child ->
                if (child.name == "transcode" || child.name in protectedDirs) return@forEach
                val containsActive = child.walkBottomUp().any { it.absolutePath in activePaths }
                if (!containsActive) {
                    child.deleteRecursively()
                }
            }
            getApplication<Application>().cacheDir.listFiles()?.forEach { child ->
                if (child.isFile && (child.name.startsWith("preview_v3_") || child.name.startsWith("preview_src_"))) {
                    child.delete()
                }
            }
            val remaining = calculateWorkCacheBytes()
            _uiState.update {
                it.copy(
                    cacheSizeBytes = remaining,
                    settingsMessage = if (isZh) "临时缓存已清理" else "Temporary cache cleared",
                )
            }
        }
    }

    fun forceFullGalleryRescan() {
        val ctx = getApplication<Application>()
        if (!checkGalleryPermission(ctx)) {
            _uiState.update { it.copy(hasGalleryPermission = false) }
            return
        }
        val prevJob = galleryScanJob
        galleryScanJob = null
        prevJob?.cancel()
        viewModelScope.launch(Dispatchers.IO) {
            prevJob?.join()
            GalleryIndexCache.clear(ctx)
            cachedSnapshot = GalleryIndexSnapshot()
            _uiState.update {
                it.copy(
                    galleryItems = emptyList(),
                    activeTab = AppTab.Gallery,
                    settingsMessage = if (isZh) "已重建相册索引，正在后台全量扫描…" else "Index cleared; full rescan started…",
                )
            }
            scanGallery(isUserRefresh = true)
        }
    }

    private fun calculateWorkCacheBytes(): Long {
        val workBytes = workRoot.walkTopDown()
            .filter { it.isFile }
            .sumOf { it.length() }
        val indexBytes = GalleryIndexCache.cacheFileSizeBytes(getApplication())
        return workBytes + indexBytes
    }

    fun refreshGalleryPermission() {
        val app = getApplication<Application>()
        val granted = checkGalleryPermission(app)
        val partial = isPartialGalleryPermission(app)
        val wasGranted = _uiState.value.hasGalleryPermission
        _uiState.update {
            it.copy(
                hasGalleryPermission = granted,
                isPartialGalleryPermission = partial,
                permissionDeniedOnce = if (granted) false else it.permissionDeniedOnce,
            )
        }
        if (granted && (!wasGranted || _uiState.value.galleryItems.isEmpty())) {
            scanGallery(isUserRefresh = false)
        }
    }

    fun onGalleryPermissionResult(@Suppress("UNUSED_PARAMETER") granted: Boolean) {
        val app = getApplication<Application>()
        val actual = checkGalleryPermission(app)
        val partial = isPartialGalleryPermission(app)
        _uiState.update {
            it.copy(
                hasGalleryPermission = actual,
                isPartialGalleryPermission = partial,
                permissionDeniedOnce = !actual,
            )
        }
        if (actual) {
            scanGallery(isUserRefresh = false)
        }
    }

    fun scanGallery(isUserRefresh: Boolean = false) {
        val ctx = getApplication<Application>()
        if (!checkGalleryPermission(ctx)) {
            _uiState.update { it.copy(hasGalleryPermission = false, isPartialGalleryPermission = false) }
            return
        }
        _uiState.update { it.copy(isPartialGalleryPermission = isPartialGalleryPermission(ctx)) }
        if (galleryScanJob?.isActive == true) {
            if (isUserRefresh) {
                _uiState.update { it.copy(isRefreshingGallery = true) }
            }
            return
        }

        galleryScanJob = viewModelScope.launch(Dispatchers.IO) {
            try {
                if (cachedSnapshot.images.isEmpty() && cachedSnapshot.videos.isEmpty()) {
                    cachedSnapshot = GalleryIndexCache.load(ctx)
                    if (cachedSnapshot.images.isNotEmpty() || cachedSnapshot.videos.isNotEmpty()) {
                        val cachedList = GalleryIndexCache.buildDynamicMediaList(cachedSnapshot)
                        _uiState.update { state ->
                            val merged = mergeScannedItems(cachedList, state.galleryItems)
                            state.copy(
                                galleryItems = merged,
                                selectedItemId = state.selectedItemId,
                            )
                        }
                    }
                }

                _uiState.update {
                    it.copy(
                        hasGalleryPermission = true,
                        isScanningGallery = true,
                        isRefreshingGallery = isUserRefresh,
                        scanProgressText = if (isZh) "正在检查新增照片…" else "Checking for new photos…",
                        statusBanner = if (isUserRefresh) null else it.statusBanner,
                    )
                }

                val scanCache = File(workRoot, "scan_cache").apply {
                    deleteRecursively()
                    mkdirs()
                }
                val (updatedSnapshot, finalList) = GalleryScanner.scanIncremental(
                    context = ctx,
                    tempCacheDir = scanCache,
                    initialSnapshot = cachedSnapshot,
                    onProgress = { done, total, found ->
                        val text = if (isZh) {
                            "正在增量扫描 $done / $total 张新照片 · 共 $found 张动态照片"
                        } else {
                            "Scanning $done / $total new photos · $found found"
                        }
                        _uiState.update { it.copy(scanProgressText = text) }
                    },
                    onPartialResults = { partialList ->
                        _uiState.update { state ->
                            val merged = mergeScannedItems(partialList, state.galleryItems)
                            state.copy(
                                galleryItems = merged,
                                selectedItemId = state.selectedItemId,
                            )
                        }
                    },
                )

                cachedSnapshot = updatedSnapshot
                _uiState.update { state ->
                    val merged = mergeScannedItems(finalList, state.galleryItems)
                    state.copy(
                        isScanningGallery = false,
                        isRefreshingGallery = false,
                        scanProgressText = null,
                        galleryItems = merged,
                        selectedItemId = state.selectedItemId?.takeIf { id -> merged.any { it.id == id } },
                    )
                }
            } catch (ce: CancellationException) {
                throw ce
            } catch (t: Throwable) {
                _uiState.update {
                    it.copy(
                        isScanningGallery = false,
                        isRefreshingGallery = false,
                        scanProgressText = null,
                        statusBanner = t.message ?: t.javaClass.simpleName,
                    )
                }
            }
        }
    }

    private fun mergeScannedItems(
        scanned: List<ScannedDynamicMedia>,
        existing: List<MediaTaskItem>,
    ): List<MediaTaskItem> {
        val prevById = existing.associateBy { it.id }
        return scanned.map { media ->
            val prev = prevById[media.id]
            MediaTaskItem(
                id = media.id,
                contentUri = media.contentUri,
                inputPath = media.filePath.orEmpty(),
                displayName = media.displayName,
                report = media.report,
                pairedVideoPath = media.pairedVideoPath,
                pairedVideoUri = media.pairedVideoUri,
                selected = prev?.selected ?: false,
                status = prev?.status ?: TaskStatus.Ready,
                outputFiles = prev?.outputFiles ?: emptyList(),
                savedGalleryUris = prev?.savedGalleryUris ?: emptyList(),
                message = prev?.message,
            )
        }
    }

    fun removeCompletedImports() {
        _uiState.update { state ->
            val remaining = state.importItems.filter { it.status != TaskStatus.Done && it.status != TaskStatus.Skipped }
            state.copy(
                importItems = remaining,
                selectedItemId = remaining.firstOrNull()?.id,
                statusBanner = null,
                statusBannerIsError = false,
            )
        }
    }

    fun clearAllImports() {
        _uiState.update { state ->
            state.copy(
                importItems = emptyList(),
                selectedItemId = null,
                statusBanner = null,
                statusBannerIsError = false,
            )
        }
    }

    fun removeImportItem(id: String) {
        _uiState.update { state ->
            val remaining = state.importItems.filterNot { it.id == id }
            state.copy(
                importItems = remaining,
                selectedItemId = if (state.selectedItemId == id) remaining.firstOrNull()?.id else state.selectedItemId,
            )
        }
    }

    fun importUris(uris: List<Uri>, onFinished: () -> Unit = {}) {
        if (uris.isEmpty()) {
            onFinished()
            return
        }
        val ctx = getApplication<Application>()
        viewModelScope.launch(Dispatchers.IO) {
            importMutex.withLock {
            try {
                _uiState.update { it.copy(isProcessing = true, statusBanner = null) }
            val batchDir = File(workRoot, "import_${System.currentTimeMillis()}").apply { mkdirs() }

            data class ImportedFileInfo(
                val uri: Uri,
                val file: File,
                val report: FfiInspectReport,
                val vivoPairId: String?,
                val isVivoMp4: Boolean,
            )

            val inspected = mutableListOf<ImportedFileInfo>()
            val failedItems = mutableListOf<MediaTaskItem>()

            for (uri in uris) {
                val file = try {
                    GalleryStorage.importUriToCache(ctx, uri, batchDir)
                } catch (err: Throwable) {
                    failedItems += MediaTaskItem(
                        contentUri = uri,
                        inputPath = "",
                        displayName = uri.lastPathSegment ?: "unknown",
                        report = FfiInspectReport(
                            path = "",
                            kind = FfiMediaKind.UNKNOWN,
                            imageFormat = null,
                            motionVersion = null,
                            assetId = null,
                            videoOffset = null,
                            videoLength = null,
                            presentationTimestampUs = null,
                            hasStillImageTime = false,
                            fileSize = 0u,
                        ),
                        status = TaskStatus.Failed,
                        message = err.message ?: (if (isZh) "文件读取失败" else "Failed to read file"),
                    )
                    continue
                }
                val report = try {
                    inspectFile(file.absolutePath)
                } catch (err: Throwable) {
                    failedItems += MediaTaskItem(
                        contentUri = uri,
                        inputPath = file.absolutePath,
                        displayName = file.name,
                        report = FfiInspectReport(
                            path = file.absolutePath,
                            kind = FfiMediaKind.UNKNOWN,
                            imageFormat = null,
                            motionVersion = null,
                            assetId = null,
                            videoOffset = null,
                            videoLength = null,
                            presentationTimestampUs = null,
                            hasStillImageTime = false,
                            fileSize = file.length().coerceAtLeast(0L).toULong(),
                        ),
                        status = TaskStatus.Failed,
                        message = err.message ?: (if (isZh) "格式解析失败" else "Failed to inspect file"),
                    )
                    continue
                }
                val vivoId = GalleryScanner.extractVivoLivePhotoId(file)
                val isVivoMp4 = file.extension.equals("mp4", ignoreCase = true) &&
                    (vivoId != null || GalleryScanner.isVivoLiveMp4File(file))
                inspected += ImportedFileInfo(uri, file, report, vivoId, isVivoMp4)
            }

            fun stemOf(name: String): String = name.substringBeforeLast('.').lowercase()

            fun isVivoVideoPair(videoPath: String?, imgVivoId: String?, vidVivoId: String?, vidIsVivoMp4: Boolean): Boolean {
                if (vidIsVivoMp4 || imgVivoId != null || vidVivoId != null) return true
                return videoPath?.lowercase(Locale.ROOT)?.endsWith(".mp4") == true
            }

            val newVideos = inspected.filter {
                it.report.kind == FfiMediaKind.LIVE_PHOTO_VIDEO || it.report.kind == FfiMediaKind.VIDEO
            }
            val consumedNewVideos = mutableSetOf<String>()
            val consumedExistingIds = mutableSetOf<String>()
            val existingItems = _uiState.value.importItems
            val updatedExisting = existingItems.toMutableList()
            val pending = mutableListOf<MediaTaskItem>()

            for (info in inspected) {
                val (uri, file, report, imgVivoId, _) = info
                when (report.kind) {
                    FfiMediaKind.MOTION_PHOTO -> {
                        pending += MediaTaskItem(
                            contentUri = uri,
                            inputPath = file.absolutePath,
                            displayName = file.name,
                            report = report,
                        )
                    }
                    FfiMediaKind.LIVE_PHOTO_IMAGE, FfiMediaKind.STILL_IMAGE -> {
                        val imgStem = stemOf(file.name)
                        val imgAssetId = report.assetId

                        // 1) Match video in same batch (Apple assetId, vivo livephoto ID, stem, or core helper)
                        val batchVideo = newVideos.firstOrNull { v ->
                            v.file.absolutePath !in consumedNewVideos &&
                                ((imgAssetId != null && v.report.assetId != null && imgAssetId.equals(v.report.assetId, ignoreCase = true)) ||
                                    (imgVivoId != null && v.vivoPairId != null && imgVivoId == v.vivoPairId) ||
                                    stemOf(v.file.name) == imgStem)
                        }
                        var pairPath: String? = batchVideo?.file?.absolutePath
                        var matchedVivoVideo = batchVideo != null &&
                            isVivoVideoPair(pairPath, imgVivoId, batchVideo.vivoPairId, batchVideo.isVivoMp4)
                        if (pairPath != null) {
                            consumedNewVideos += pairPath
                        } else {
                            pairPath = findLivePhotoPair(file.absolutePath)
                            if (pairPath != null) {
                                consumedNewVideos += pairPath
                                val pFile = File(pairPath)
                                matchedVivoVideo = isVivoVideoPair(
                                    pairPath,
                                    imgVivoId,
                                    GalleryScanner.extractVivoLivePhotoId(pFile),
                                    GalleryScanner.isVivoLiveMp4File(pFile),
                                )
                            }
                        }

                        // 2) Cross-match against previously imported standalone video in importItems
                        if (pairPath == null) {
                            val existingVid = updatedExisting.firstOrNull { ex ->
                                ex.id !in consumedExistingIds &&
                                    (ex.report.kind == FfiMediaKind.LIVE_PHOTO_VIDEO || ex.report.kind == FfiMediaKind.VIDEO) &&
                                    ((imgAssetId != null && ex.report.assetId != null && imgAssetId.equals(ex.report.assetId, ignoreCase = true)) ||
                                        (imgVivoId != null && ex.vivoPairId != null && imgVivoId == ex.vivoPairId) ||
                                        stemOf(ex.displayName) == imgStem)
                            }
                            if (existingVid != null) {
                                pairPath = existingVid.inputPath
                                matchedVivoVideo = isVivoVideoPair(
                                    pairPath,
                                    imgVivoId,
                                    existingVid.vivoPairId,
                                    GalleryScanner.isVivoLiveMp4File(File(existingVid.inputPath)),
                                )
                                consumedExistingIds += existingVid.id
                            }
                        }

                        val effectiveReport = if (pairPath != null && matchedVivoVideo && report.motionVersion == null) {
                            report.copy(motionVersion = "vivo_live")
                        } else {
                            report
                        }

                        val msg = if (pairPath == null) {
                            if (isZh) {
                                when {
                                    imgVivoId != null -> "旧版 vivo 动态照片，请同时选入对应的 .mp4 视频以自动配对"
                                    report.kind == FfiMediaKind.LIVE_PHOTO_IMAGE -> "苹果实况照片，请通过“选文件”补充对应的 .mov 视频"
                                    else -> "普通静态照片；如为实况/旧版 vivo 动态照片，请补充对应的 .mov / .mp4 视频"
                                }
                            } else {
                                when {
                                    imgVivoId != null -> "Legacy vivo Live Photo — also pick its matching .mp4 video to pair"
                                    report.kind == FfiMediaKind.LIVE_PHOTO_IMAGE -> "Apple Live Photo — also pick its matching .mov video via Files"
                                    else -> "Still photo; for Apple or legacy vivo Live Photos also pick its .mov / .mp4 video"
                                }
                            }
                        } else {
                            null
                        }
                        pending += MediaTaskItem(
                            contentUri = uri,
                            inputPath = file.absolutePath,
                            displayName = file.name,
                            report = effectiveReport,
                            pairedVideoPath = pairPath,
                            vivoPairId = imgVivoId,
                            status = if (pairPath != null) TaskStatus.Ready else TaskStatus.Skipped,
                            message = msg,
                        )
                    }
                    else -> Unit
                }
            }

            // Try pairing remaining new videos with previously imported unpaired images
            for (vInfo in newVideos) {
                val (uri, file, report, vidVivoId, vidIsVivoMp4) = vInfo
                if (file.absolutePath in consumedNewVideos) continue
                val vidStem = stemOf(file.name)
                val vidAssetId = report.assetId
                val matchIdx = updatedExisting.indexOfFirst { ex ->
                    !ex.isMotionPhoto &&
                        ex.pairedVideoPath == null &&
                        ex.pairedVideoUri == null &&
                        (ex.report.kind == FfiMediaKind.LIVE_PHOTO_IMAGE || ex.report.kind == FfiMediaKind.STILL_IMAGE) &&
                        ((vidAssetId != null && ex.report.assetId != null && vidAssetId.equals(ex.report.assetId, ignoreCase = true)) ||
                            (vidVivoId != null && ex.vivoPairId != null && vidVivoId == ex.vivoPairId) ||
                            stemOf(ex.displayName) == vidStem)
                }
                if (matchIdx >= 0) {
                    val target = updatedExisting[matchIdx]
                    val isVivoPair = isVivoVideoPair(file.absolutePath, target.vivoPairId, vidVivoId, vidIsVivoMp4)
                    val updatedReport = if (isVivoPair && target.report.motionVersion == null) {
                        target.report.copy(motionVersion = "vivo_live")
                    } else {
                        target.report
                    }
                    updatedExisting[matchIdx] = target.copy(
                        report = updatedReport,
                        pairedVideoPath = file.absolutePath,
                        pairedVideoUri = uri,
                        vivoPairId = target.vivoPairId ?: vidVivoId,
                        status = TaskStatus.Ready,
                        message = null,
                    )
                    consumedNewVideos += file.absolutePath
                } else {
                    val msg = if (isZh) {
                        if (vidVivoId != null || vidIsVivoMp4) {
                            "旧版 vivo 动态视频，请再选入对应的照片文件以自动配对"
                        } else {
                            "单独的视频文件，请再选入对应的照片文件以自动配对"
                        }
                    } else {
                        if (vidVivoId != null || vidIsVivoMp4) {
                            "Legacy vivo Live video — pick its matching photo to pair automatically"
                        } else {
                            "Standalone video — pick its matching photo to pair automatically"
                        }
                    }
                    pending += MediaTaskItem(
                        contentUri = uri,
                        inputPath = file.absolutePath,
                        displayName = file.name,
                        report = report,
                        vivoPairId = vidVivoId,
                        status = TaskStatus.Skipped,
                        message = msg,
                    )
                }
            }

            val finalExisting = updatedExisting.filterNot { it.id in consumedExistingIds }
                val hasPhotoPickerUri = uris.any { uri ->
                    (uri.authority == android.provider.MediaStore.AUTHORITY && uri.path?.startsWith("/picker") == true) ||
                        uri.authority?.contains("photopicker", ignoreCase = true) == true
                }
                val pickerGpsNotice = if (hasPhotoPickerUri && (pending.isNotEmpty() || updatedExisting.size > existingItems.size)) {
                    if (isZh) {
                        "提示：系统「选照片」会出于隐私移除照片拍摄地点，如需保留位置请改用「图库」页或「选文件」"
                    } else {
                        "Note: Android Photo Picker strips GPS location; use the Gallery tab or \"Files\" to preserve location metadata"
                    }
                } else {
                    null
                }
                _uiState.update { state ->
                    val merged = finalExisting + pending + failedItems
                    state.copy(
                        importItems = merged,
                        selectedItemId = state.selectedItemId ?: merged.firstOrNull()?.id,
                        statusBanner = pickerGpsNotice ?: state.statusBanner,
                        statusBannerIsError = if (pickerGpsNotice != null) false else state.statusBannerIsError,
                    )
                }
            } finally {
                if (conversionJob?.isActive != true) {
                    _uiState.update { it.copy(isProcessing = false) }
                }
                onFinished()
            }
            }
        }
    }

    fun convertSelectedGalleryItems() {
        val state = _uiState.value
        val targets = state.currentList.filter { it.selected && it.isConvertible }
        runBatchConvert(targets, isGallery = true)
    }

    fun convertImportQueue() {
        val state = _uiState.value
        val targets = state.importItems.filter { it.isConvertible && it.status != TaskStatus.Done }
        runBatchConvert(targets, isGallery = false)
    }

    fun retryItem(id: String, isGallery: Boolean) {
        val state = _uiState.value
        val list = if (isGallery) state.galleryItems else state.importItems
        val target = list.firstOrNull { it.id == id && it.isConvertible } ?: return
        runBatchConvert(listOf(target), isGallery = isGallery)
    }

    fun retryFailedItems() {
        val state = _uiState.value
        if (state.isProcessing || state.lastFailedIds.isEmpty()) return
        val idSet = state.lastFailedIds.toSet()
        val list = if (state.lastFailedIsGallery) state.galleryItems else state.importItems
        val targets = list.filter { it.id in idSet && it.isConvertible }
        if (targets.isEmpty()) {
            _uiState.update { it.copy(lastFailedIds = emptyList()) }
            return
        }
        runBatchConvert(targets, isGallery = state.lastFailedIsGallery)
    }

    fun cancelConversion() {
        val job = conversionJob ?: return
        conversionToken.incrementAndGet()
        job.cancel()
        conversionJob = null
        _uiState.update { state ->
            state.copy(
                isProcessing = false,
                convertDone = 0,
                convertTotal = 0,
                galleryItems = state.galleryItems.map {
                    if (it.status == TaskStatus.Converting) it.copy(status = TaskStatus.Ready) else it
                },
                importItems = state.importItems.map {
                    if (it.status == TaskStatus.Converting) it.copy(status = TaskStatus.Ready) else it
                },
                statusBanner = if (isZh) "已取消转换" else "Conversion cancelled",
            )
        }
    }

    private fun runBatchConvert(targets: List<MediaTaskItem>, isGallery: Boolean) {
        val state = _uiState.value
        if (state.isProcessing || targets.isEmpty()) return

        val ctx = getApplication<Application>()
        val mode = if (state.compatMode) FfiConvertMode.COMPAT else FfiConvertMode.LOSSLESS
        val tc = if (state.compatMode) transcoder else null
        val saveGallery = state.autoSaveToGallery

        val selectedTargetFormat = state.targetFormat
        val myToken = conversionToken.incrementAndGet()

        conversionJob = viewModelScope.launch(Dispatchers.IO) {
            _uiState.update {
                it.copy(
                    isProcessing = true,
                    convertDone = 0,
                    convertTotal = targets.size,
                    statusBanner = null,
                    statusBannerIsError = false,
                    lastFailedIds = emptyList(),
                    lastConvertedOriginalUris = emptyList(),
                    recentGalleryOutputs = if (isGallery) emptyList() else it.recentGalleryOutputs,
                )
            }
            val batchTs = System.currentTimeMillis()
            val outRootDir = File(workRoot, "out_$batchTs").apply { mkdirs() }
            val convertTempDir = File(workRoot, "convert_tmp_$batchTs").apply { mkdirs() }
            activeWorkDirs.add(outRootDir.name)
            activeWorkDirs.add(convertTempDir.name)
            val okCount = AtomicInteger(0)
            val skipCount = AtomicInteger(0)
            val failCount = AtomicInteger(0)
            val failedIds = Collections.synchronizedList(mutableListOf<String>())
            val convertedOriginalUris = Collections.synchronizedList(mutableListOf<Uri>())
            val cancelled = AtomicBoolean(false)
            val batchGalleryOuts = Collections.synchronizedList(mutableListOf<String>())
            transcoder.resetGainMapLossCount()
            val semaphore = Semaphore(permits = 2)

            try {
                coroutineScope {
                    targets.mapIndexed { index, item ->
                        async(Dispatchers.IO) {
                            semaphore.withPermit {
                                if (!isActive || conversionToken.get() != myToken) {
                                    cancelled.set(true)
                                    return@withPermit
                                }
                                val resolvedTarget = resolveTargetFormat(selectedTargetFormat, item)

                                if (item.alreadyMatchesTarget(resolvedTarget)) {
                                    val skipNow = skipCount.incrementAndGet()
                                    val skipMsg = if (isZh) "已是目标格式，已跳过" else "Already target format; skipped"
                                    if (conversionToken.get() == myToken) {
                                        updateItem(item.id, isGallery) {
                                            it.copy(
                                                status = if (isGallery) TaskStatus.Ready else TaskStatus.Skipped,
                                                selected = false,
                                                message = skipMsg,
                                            )
                                        }
                                        _uiState.update { it.copy(convertDone = okCount.get() + skipNow + failCount.get()) }
                                    }
                                    return@withPermit
                                }

                                if (conversionToken.get() == myToken) {
                                    updateItem(item.id, isGallery) { it.copy(status = TaskStatus.Converting, message = null) }
                                }
                                val itemOutDir = File(outRootDir, "$index").apply { mkdirs() }
                                val itemTempDir = File(convertTempDir, "$index").apply { mkdirs() }
                                try {
                                    val outputPaths = mutableListOf<String>()
                                    val savedUris = mutableListOf<Uri>()
                                    val infoMsg: String

                                    val resolvedInputPath = if (
                                        isGallery &&
                                        item.contentUri != null &&
                                        item.contentUri.authority == android.provider.MediaStore.AUTHORITY
                                    ) {
                                        runCatching {
                                            GalleryStorage.importUriToCache(ctx, item.contentUri, itemTempDir).absolutePath
                                        }.getOrElse { err ->
                                            if (item.inputPath.isNotEmpty() && File(item.inputPath).canRead()) {
                                                item.inputPath
                                            } else {
                                                throw err
                                            }
                                        }
                                    } else if (item.inputPath.isNotEmpty() && File(item.inputPath).canRead()) {
                                        item.inputPath
                                    } else {
                                        val uri = item.contentUri ?: error("Missing media URI for ${item.displayName}")
                                        GalleryStorage.importUriToCache(ctx, uri, itemTempDir).absolutePath
                                    }

                                    val resolvedVideoPath = when {
                                        isGallery &&
                                            item.pairedVideoUri != null &&
                                            item.pairedVideoUri.authority == android.provider.MediaStore.AUTHORITY ->
                                            runCatching {
                                                GalleryStorage.importUriToCache(ctx, item.pairedVideoUri, itemTempDir).absolutePath
                                            }.getOrElse { err ->
                                                if (item.pairedVideoPath != null && File(item.pairedVideoPath).canRead()) {
                                                    item.pairedVideoPath
                                                } else {
                                                    throw err
                                                }
                                            }
                                        item.pairedVideoPath != null && File(item.pairedVideoPath).canRead() -> item.pairedVideoPath
                                        item.pairedVideoUri != null ->
                                            GalleryStorage.importUriToCache(ctx, item.pairedVideoUri, itemTempDir).absolutePath
                                        else -> item.pairedVideoPath
                                    }
                                    val sourceDateTakenMs = if (saveGallery) {
                                        GalleryStorage.resolveDateTakenMs(ctx, item.contentUri, resolvedInputPath)
                                    } else {
                                        null
                                    }

                                    when (resolvedTarget) {
                                        TargetFormat.LivePhoto -> {
                                            val motionInputPath = if (resolvedVideoPath != null) {
                                                val bridgeDir = File(itemTempDir, "pair_bridge").apply { mkdirs() }
                                                convertLiveToMotion(
                                                    imagePath = resolvedInputPath,
                                                    videoPath = resolvedVideoPath,
                                                    outputDir = bridgeDir.absolutePath,
                                                    overwrite = true,
                                                    mode = mode,
                                                    transcoder = tc,
                                                ).outputPath
                                            } else {
                                                resolvedInputPath
                                            }
                                            val res = convertMotionToLive(
                                                inputPath = motionInputPath,
                                                outputDir = itemOutDir.absolutePath,
                                                overwrite = true,
                                                assetId = null,
                                                mode = mode,
                                                transcoder = tc,
                                            )
                                            outputPaths += listOf(res.imagePath, res.videoPath)
                                            if (!isActive || conversionToken.get() != myToken) throw CancellationException("Conversion cancelled")
                                            if (saveGallery) {
                                                savedUris += GalleryStorage.saveImageToGallery(ctx, File(res.imagePath), sourceDateTakenMs)
                                                savedUris += GalleryStorage.saveVideoToGallery(ctx, File(res.videoPath), sourceDateTakenMs)
                                            }
                                            infoMsg = if (isZh) "已转为苹果实况照片（照片 + 视频）" else "Converted to Apple Live Photo"
                                        }
                                        TargetFormat.MotionPhoto -> {
                                            val res = convertLiveToMotion(
                                                imagePath = resolvedInputPath,
                                                videoPath = resolvedVideoPath,
                                                outputDir = itemOutDir.absolutePath,
                                                overwrite = true,
                                                mode = mode,
                                                transcoder = tc,
                                            )
                                            outputPaths += res.outputPath
                                            if (!isActive || conversionToken.get() != myToken) throw CancellationException("Conversion cancelled")
                                            if (saveGallery) {
                                                savedUris += GalleryStorage.saveImageToGallery(ctx, File(res.outputPath), sourceDateTakenMs)
                                            }
                                            infoMsg = if (isZh) "已转为谷歌动态照片" else "Converted to Google Motion Photo"
                                        }
                                        TargetFormat.HuaweiLive -> {
                                            val res = convertToHuaweiLive(
                                                imagePath = resolvedInputPath,
                                                videoPath = resolvedVideoPath,
                                                outputDir = itemOutDir.absolutePath,
                                                overwrite = true,
                                                mode = mode,
                                                transcoder = tc,
                                            )
                                            outputPaths += res.outputPath
                                            if (!isActive || conversionToken.get() != myToken) throw CancellationException("Conversion cancelled")
                                            if (saveGallery) {
                                                savedUris += GalleryStorage.saveImageToGallery(ctx, File(res.outputPath), sourceDateTakenMs)
                                            }
                                            infoMsg = if (isZh) "已转为华为动态照片" else "Converted to Huawei Dynamic Photo"
                                        }
                                        TargetFormat.VivoLive -> {
                                            val res = convertToVivoLive(
                                                imagePath = resolvedInputPath,
                                                videoPath = resolvedVideoPath,
                                                outputDir = itemOutDir.absolutePath,
                                                overwrite = true,
                                                mode = mode,
                                                transcoder = tc,
                                            )
                                            outputPaths += res.outputPath
                                            if (!isActive || conversionToken.get() != myToken) throw CancellationException("Conversion cancelled")
                                            if (saveGallery) {
                                                savedUris += GalleryStorage.saveImageToGallery(ctx, File(res.outputPath), sourceDateTakenMs)
                                            }
                                            infoMsg = if (isZh) "已转为新版 vivo 动态照片" else "Converted to vivo Live (New)"
                                        }
                                        TargetFormat.Auto -> error("Unreachable")
                                    }

                                    if (!isActive || conversionToken.get() != myToken) throw CancellationException("Conversion cancelled")
                                    okCount.incrementAndGet()
                                    if (isGallery) {
                                        batchGalleryOuts.addAll(outputPaths)
                                        if (saveGallery) {
                                            item.contentUri?.let { convertedOriginalUris.add(it) }
                                            item.pairedVideoUri?.let { convertedOriginalUris.add(it) }
                                        }
                                    }
                                    updateItem(item.id, isGallery) {
                                        it.copy(
                                            status = TaskStatus.Done,
                                            selected = false,
                                            outputFiles = outputPaths,
                                            savedGalleryUris = savedUris,
                                            message = infoMsg,
                                        )
                                    }
                                } catch (e: CancellationException) {
                                    cancelled.set(true)
                                    if (conversionToken.get() == myToken) {
                                        updateItem(item.id, isGallery) { it.copy(status = TaskStatus.Ready) }
                                    }
                                    throw e
                                } catch (t: Throwable) {
                                    failCount.incrementAndGet()
                                    failedIds.add(item.id)
                                    val rawMsg = t.message ?: t.javaClass.simpleName
                                    val readable = if (rawMsg.contains("HEIC still images require HEIC->JPEG transcoding")) {
                                        if (isZh) {
                                            "该照片为 HEIC 格式，转为安卓动态照片需开启底部「兼容模式」（仅图片转 JPEG，视频流仍无损直拷）"
                                        } else {
                                            "HEIC image requires enabling \"Compat\" mode below (converts HEIC to JPEG while copying video bit-exact)"
                                        }
                                    } else {
                                        rawMsg
                                    }
                                    if (conversionToken.get() == myToken) {
                                        updateItem(item.id, isGallery) {
                                            it.copy(
                                                status = TaskStatus.Failed,
                                                message = readable,
                                            )
                                        }
                                    }
                                } finally {
                                    if (conversionToken.get() == myToken) {
                                        _uiState.update { it.copy(convertDone = okCount.get() + skipCount.get() + failCount.get()) }
                                    }
                                }
                            }
                        }
                    }.awaitAll()
                }
            } finally {
                convertTempDir.deleteRecursively()
                activeWorkDirs.remove(convertTempDir.name)
                activeWorkDirs.remove(outRootDir.name)
                if (conversionJob == coroutineContext[Job]) {
                    conversionJob = null
                }
            }

            if (!cancelled.get() && isActive && conversionToken.get() == myToken) {
                val ok = okCount.get()
                val skip = skipCount.get()
                val fail = failCount.get()
                val hdrLostCount = transcoder.consumeGainMapLossCount()
                val missingGpsPerm = isGallery && ok > 0 && !hasMediaLocationPermission(ctx)
                val banner = if (isZh) {
                    buildString {
                        append("转换完成：成功 $ok 张")
                        if (skip > 0) append("，跳过同格式 $skip 张")
                        if (fail > 0) append("，失败 $fail 张")
                        if (hdrLostCount > 0) append("；$hdrLostCount 张照片的 HDR 高动态光影效果因当前安卓版本低于 14，转换后已退回普通亮度")
                        if (missingGpsPerm) append("；未授予媒体位置权限，转换后照片可能不含拍摄地点（可在系统设置开启或改用「选文件」）")
                    }
                } else {
                    buildString {
                        append("Finished: $ok succeeded")
                        if (skip > 0) append(", $skip skipped")
                        if (fail > 0) append(", $fail failed")
                        if (hdrLostCount > 0) append("; $hdrLostCount photo(s) fell back to standard brightness because HDR preservation requires Android 14+")
                        if (missingGpsPerm) append("; media location permission is off, so GPS metadata may be stripped (enable in Settings or use Files)")
                    }
                }
                _uiState.update {
                    it.copy(
                        isProcessing = false,
                        convertDone = 0,
                        convertTotal = 0,
                        statusBanner = banner,
                        statusBannerIsError = fail > 0,
                        lastFailedIds = failedIds.toList(),
                        lastFailedIsGallery = isGallery,
                        lastConvertedOriginalUris = convertedOriginalUris.distinct(),
                        recentGalleryOutputs = if (isGallery) batchGalleryOuts.toList() else it.recentGalleryOutputs,
                    )
                }
                if (saveGallery && ok > 0 && _uiState.value.hasGalleryPermission) {
                    scanGallery(isUserRefresh = false)
                }
            }
        }
    }

    private fun updateItem(
        id: String,
        isGallery: Boolean,
        transform: (MediaTaskItem) -> MediaTaskItem,
    ) {
        _uiState.update { state ->
            if (isGallery) {
                state.copy(galleryItems = state.galleryItems.map { if (it.id == id) transform(it) else it })
            } else {
                state.copy(importItems = state.importItems.map { if (it.id == id) transform(it) else it })
            }
        }
    }

    companion object {
        fun requiredGalleryPermissions(): Array<String> {
            return when {
                Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE -> arrayOf(
                    Manifest.permission.READ_MEDIA_IMAGES,
                    Manifest.permission.READ_MEDIA_VIDEO,
                    Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED,
                    Manifest.permission.ACCESS_MEDIA_LOCATION,
                )
                Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU -> arrayOf(
                    Manifest.permission.READ_MEDIA_IMAGES,
                    Manifest.permission.READ_MEDIA_VIDEO,
                    Manifest.permission.ACCESS_MEDIA_LOCATION,
                )
                Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q -> arrayOf(
                    Manifest.permission.READ_EXTERNAL_STORAGE,
                    Manifest.permission.ACCESS_MEDIA_LOCATION,
                )
                else -> arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE)
            }
        }

        fun hasMediaLocationPermission(app: Application): Boolean {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return true
            return ContextCompat.checkSelfPermission(app, Manifest.permission.ACCESS_MEDIA_LOCATION) ==
                PackageManager.PERMISSION_GRANTED
        }

        fun checkGalleryPermission(app: Application): Boolean {
            return when {
                Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE -> {
                    ContextCompat.checkSelfPermission(app, Manifest.permission.READ_MEDIA_IMAGES) ==
                        PackageManager.PERMISSION_GRANTED ||
                        ContextCompat.checkSelfPermission(app, Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED) ==
                        PackageManager.PERMISSION_GRANTED
                }
                Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU -> {
                    ContextCompat.checkSelfPermission(app, Manifest.permission.READ_MEDIA_IMAGES) ==
                        PackageManager.PERMISSION_GRANTED
                }
                else -> {
                    ContextCompat.checkSelfPermission(app, Manifest.permission.READ_EXTERNAL_STORAGE) ==
                        PackageManager.PERMISSION_GRANTED
                }
            }
        }

        fun isPartialGalleryPermission(app: Application): Boolean {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE) return false
            val hasFullImages = ContextCompat.checkSelfPermission(app, Manifest.permission.READ_MEDIA_IMAGES) ==
                PackageManager.PERMISSION_GRANTED
            val hasSelected = ContextCompat.checkSelfPermission(app, Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED) ==
                PackageManager.PERMISSION_GRANTED
            return !hasFullImages && hasSelected
        }
    }
}
