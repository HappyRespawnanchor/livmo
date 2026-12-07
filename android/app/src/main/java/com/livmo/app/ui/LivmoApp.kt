package com.livmo.app.ui

import android.app.Activity
import android.app.RecoverableSecurityException
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import android.graphics.Matrix
import android.graphics.SurfaceTexture
import android.media.ExifInterface
import android.media.MediaPlayer
import android.net.Uri
import android.os.Build
import android.provider.MediaStore
import android.provider.Settings
import android.util.LruCache
import android.util.Size
import android.view.Surface
import android.view.TextureView
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import com.livmo.app.media.GalleryStorage
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.draganddrop.dragAndDropTarget
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.KeyboardArrowRight
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.ArrowDropDown
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Collections
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.DoneAll
import androidx.compose.material.icons.rounded.ErrorOutline
import androidx.compose.material.icons.rounded.ExpandLess
import androidx.compose.material.icons.rounded.ExpandMore
import androidx.compose.material.icons.rounded.FolderOpen
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Movie
import androidx.compose.material.icons.rounded.PhotoLibrary
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.PlayCircle
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material.icons.rounded.UploadFile
import androidx.compose.material.icons.rounded.WbSunny
import androidx.compose.material3.AssistChip
import androidx.compose.material3.AssistChipDefaults
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draganddrop.DragAndDropEvent
import androidx.compose.ui.draganddrop.DragAndDropTarget
import androidx.compose.ui.draganddrop.toAndroidDragEvent
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.boundsInParent
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalViewConfiguration
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.FileProvider
import androidx.lifecycle.viewmodel.compose.viewModel
import com.livmo.app.BuildConfig
import com.livmo.app.R
import com.livmo.app.data.AppLanguage
import com.livmo.app.data.OpenSourceLicenses
import com.livmo.app.data.OpenSourceLibrary
import com.livmo.app.data.TargetFormat
import com.livmo.app.data.ThemeMode
import com.livmo.app.viewmodel.AppTab
import com.livmo.app.viewmodel.GalleryFilter
import com.livmo.app.viewmodel.LivmoUiState
import com.livmo.app.viewmodel.LivmoViewModel
import com.livmo.app.viewmodel.MediaTaskItem
import com.livmo.app.viewmodel.TaskStatus
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.livmo_ffi.FfiMediaKind
import uniffi.livmo_ffi.coreVersion
import java.io.File
import java.io.RandomAccessFile
import java.util.Locale
import kotlin.math.abs
import kotlin.math.hypot

private enum class ScreenRoute {
    Main,
    Settings,
    Licenses,
}


@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun LivmoApp(vm: LivmoViewModel = viewModel()) {
    val state by vm.uiState.collectAsState()
    val context = LocalContext.current
    var route by rememberSaveable { mutableStateOf(ScreenRoute.Main) }

    BackHandler(enabled = route != ScreenRoute.Main) {
        route = if (route == ScreenRoute.Licenses) ScreenRoute.Settings else ScreenRoute.Main
    }

    if (route == ScreenRoute.Licenses) {
        OpenSourceLicensesScreen(onBack = { route = ScreenRoute.Settings })
        return
    }

    if (route == ScreenRoute.Settings) {
        SettingsScreen(
            state = state,
            onBack = { route = ScreenRoute.Main },
            onCompatChanged = vm::setCompatMode,
            onAutoSaveChanged = vm::setAutoSaveToGallery,
            onTargetFormatChanged = vm::setTargetFormat,
            onThemeModeChanged = vm::setThemeMode,
            onDynamicColorChanged = vm::setDynamicColor,
            onLanguageChanged = vm::setAppLanguage,
            onRebuildGalleryIndex = {
                vm.forceFullGalleryRescan()
                route = ScreenRoute.Main
            },
            onClearCache = vm::clearAppCache,
            onOpenLicenses = { route = ScreenRoute.Licenses },
        )
        return
    }

    val permissionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestMultiplePermissions()
    ) { result ->
        val granted = result.values.any { it }
        vm.onGalleryPermissionResult(granted)
    }

    val photoPickerLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.PickMultipleVisualMedia(maxItems = 50)
    ) { uris ->
        vm.importUris(uris)
    }

    val filesPickerLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenMultipleDocuments()
    ) { uris ->
        vm.importUris(uris)
    }

    var pendingDeleteCount by rememberSaveable { mutableStateOf(0) }
    var pendingApi29DeleteUris by rememberSaveable { mutableStateOf(emptyList<String>()) }
    var api29DeletedSoFar by rememberSaveable { mutableStateOf(0) }

    lateinit var deleteOriginalsLauncher: androidx.activity.compose.ManagedActivityResultLauncher<IntentSenderRequest, androidx.activity.result.ActivityResult>

    fun drainApi29DeleteQueue(queue: List<String>, deletedAcc: Int) {
        var deleted = deletedAcc
        for (idx in queue.indices) {
            val uri = Uri.parse(queue[idx])
            try {
                if (context.contentResolver.delete(uri, null, null) > 0) {
                    deleted++
                }
            } catch (sec: SecurityException) {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q && sec is RecoverableSecurityException) {
                    api29DeletedSoFar = deleted
                    pendingApi29DeleteUris = ArrayList(queue.subList(idx, queue.size))
                    deleteOriginalsLauncher.launch(
                        IntentSenderRequest.Builder(sec.userAction.actionIntent.intentSender).build()
                    )
                    return
                }
            }
        }
        pendingApi29DeleteUris = emptyList()
        api29DeletedSoFar = 0
        if (deleted > 0) {
            vm.onOriginalsDeleted(deleted)
        }
    }

    deleteOriginalsLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.StartIntentSenderForResult()
    ) { res ->
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            if (res.resultCode == Activity.RESULT_OK && pendingDeleteCount > 0) {
                vm.onOriginalsDeleted(pendingDeleteCount)
            }
            pendingDeleteCount = 0
        } else if (pendingApi29DeleteUris.isNotEmpty()) {
            if (res.resultCode == Activity.RESULT_OK) {
                val queue = pendingApi29DeleteUris
                var deleted = api29DeletedSoFar
                runCatching {
                    if (context.contentResolver.delete(Uri.parse(queue[0]), null, null) > 0) {
                        deleted++
                    }
                }
                drainApi29DeleteQueue(queue.drop(1), deleted)
            } else {
                val deleted = api29DeletedSoFar
                pendingApi29DeleteUris = emptyList()
                api29DeletedSoFar = 0
                if (deleted > 0) {
                    vm.onOriginalsDeleted(deleted)
                }
            }
        }
    }

    val requestDeleteOriginals: () -> Unit = {
        val uris = state.lastConvertedOriginalUris
        if (uris.isNotEmpty()) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                runCatching {
                    pendingDeleteCount = uris.size
                    val pi = MediaStore.createDeleteRequest(context.contentResolver, uris)
                    deleteOriginalsLauncher.launch(IntentSenderRequest.Builder(pi.intentSender).build())
                }.onFailure {
                    pendingDeleteCount = 0
                }
            } else {
                drainApi29DeleteQueue(uris.map { it.toString() }, 0)
            }
        }
    }

    var showMobileInspector by rememberSaveable { mutableStateOf(false) }

    val openPhotoPicker = {
        photoPickerLauncher.launch(
            PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageAndVideo)
        )
    }
    val openFilePicker = {
        filesPickerLauncher.launch(arrayOf("image/*", "video/*", "*/*"))
    }
    val shareOutputs: (List<String>) -> Unit = { paths ->
        val uris = ArrayList(paths.map { path ->
            FileProvider.getUriForFile(
                context,
                "${context.packageName}.fileprovider",
                File(path)
            )
        })
        if (uris.isNotEmpty()) {
            val intent = if (uris.size == 1) {
                Intent(Intent.ACTION_SEND).apply {
                    type = "*/*"
                    putExtra(Intent.EXTRA_STREAM, uris.first())
                }
            } else {
                Intent(Intent.ACTION_SEND_MULTIPLE).apply {
                    type = "*/*"
                    putParcelableArrayListExtra(Intent.EXTRA_STREAM, uris)
                }
            }.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            context.startActivity(Intent.createChooser(intent, context.getString(R.string.share_output)))
        }
    }

    BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
        // 3 adaptive classes:
        // - Phone portrait: bottom NavigationBar + single pane
        // - Phone landscape (isCompactHeight && maxWidth >= 600.dp): left NavigationRail + slim TopAppBar + full-width single pane
        // - Tablet (minOf >= 600.dp): left NavigationRail + permanent split-pane inspector
        val isCompactHeight = maxHeight < 480.dp
        val useNavRail = maxWidth >= 600.dp
        val showSideInspector = minOf(maxWidth, maxHeight) >= 600.dp

        Scaffold(
            topBar = {
                TopAppBar(
                    expandedHeight = if (isCompactHeight) 48.dp else TopAppBarDefaults.TopAppBarExpandedHeight,
                    colors = TopAppBarDefaults.topAppBarColors(
                        containerColor = MaterialTheme.colorScheme.background
                    ),
                    title = {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(if (isCompactHeight) 8.dp else 10.dp)
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(if (isCompactHeight) 28.dp else 36.dp)
                                    .clip(MaterialTheme.shapes.small)
                                    .background(MaterialTheme.colorScheme.primaryContainer),
                                contentAlignment = Alignment.Center
                            ) {
                                Icon(
                                    painter = painterResource(R.drawable.ic_livmo_mark),
                                    contentDescription = null,
                                    tint = MaterialTheme.colorScheme.onPrimaryContainer,
                                    modifier = Modifier.size(if (isCompactHeight) 18.dp else 22.dp)
                                )
                            }
                            if (isCompactHeight) {
                                Text(
                                    text = stringResource(R.string.app_name),
                                    style = MaterialTheme.typography.titleMedium
                                )
                            } else {
                                Column {
                                    Text(
                                        text = stringResource(R.string.app_name),
                                        style = MaterialTheme.typography.titleLarge
                                    )
                                    Text(
                                        text = stringResource(R.string.tagline),
                                        style = MaterialTheme.typography.labelMedium,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant
                                    )
                                }
                            }
                        }
                    },
                    actions = {
                        IconButton(
                            onClick = {
                                vm.clearSettingsMessage()
                                vm.refreshCacheSize()
                                route = ScreenRoute.Settings
                            }
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Settings,
                                contentDescription = stringResource(R.string.settings_title)
                            )
                        }
                    }
                )
            },
            bottomBar = {
                if (!useNavRail) {
                    NavigationBar {
                        NavigationBarItem(
                            selected = state.activeTab == AppTab.Gallery,
                            onClick = { vm.setTab(AppTab.Gallery) },
                            icon = { Icon(Icons.Rounded.Collections, contentDescription = null) },
                            label = { Text(stringResource(R.string.tab_gallery), maxLines = 1) }
                        )
                        NavigationBarItem(
                            selected = state.activeTab == AppTab.Import,
                            onClick = { vm.setTab(AppTab.Import) },
                            icon = { Icon(Icons.Rounded.UploadFile, contentDescription = null) },
                            label = { Text(stringResource(R.string.tab_import), maxLines = 1) }
                        )
                    }
                }
            }
        ) { innerPadding ->
            Row(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(innerPadding)
            ) {
                if (useNavRail) {
                    NavigationRail(
                        containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
                        windowInsets = WindowInsets.displayCutout.only(WindowInsetsSides.Start)
                    ) {
                        Spacer(Modifier.height(if (isCompactHeight) 4.dp else 12.dp))
                        NavigationRailItem(
                            selected = state.activeTab == AppTab.Gallery,
                            onClick = { vm.setTab(AppTab.Gallery) },
                            icon = { Icon(Icons.Rounded.Collections, contentDescription = null) },
                            label = { Text(stringResource(R.string.tab_gallery), maxLines = 1) }
                        )
                        NavigationRailItem(
                            selected = state.activeTab == AppTab.Import,
                            onClick = { vm.setTab(AppTab.Import) },
                            icon = { Icon(Icons.Rounded.UploadFile, contentDescription = null) },
                            label = { Text(stringResource(R.string.tab_import), maxLines = 1) }
                        )
                    }
                }

                Box(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight()
                        .windowInsetsPadding(WindowInsets.displayCutout.only(WindowInsetsSides.End))
                ) {
                    when (state.activeTab) {
                        AppTab.Gallery -> GalleryTabContent(
                            state = state,
                            isExpanded = showSideInspector,
                            isCompactHeight = isCompactHeight,
                            onRequestPermission = {
                                permissionLauncher.launch(LivmoViewModel.requiredGalleryPermissions())
                            },
                            onRefreshGallery = { vm.scanGallery(isUserRefresh = true) },
                            onSwitchToImport = { vm.setTab(AppTab.Import) },
                            onFilterChanged = vm::setGalleryFilter,
                            onSetSelectionMode = vm::setGallerySelectionMode,
                            onToggleSelect = { item ->
                                vm.selectItem(item.id)
                                vm.toggleGallerySelection(item.id)
                            },
                            onSelectSingle = { item ->
                                vm.selectItem(if (state.selectedItemId == item.id) null else item.id)
                            },
                            onRangeSelect = vm::applyGalleryRangeSelection,
                            onToggleSelectAll = vm::toggleSelectAllCurrentGallery,
                            onInspect = { item ->
                                vm.selectItem(item.id)
                                if (!showSideInspector) showMobileInspector = true
                            },
                            onConvertSelected = vm::convertSelectedGalleryItems,
                            onCancelConversion = vm::cancelConversion,
                            onRetryItem = { id -> vm.retryItem(id, isGallery = true) },
                            onRetryFailed = vm::retryFailedItems,
                            onDeleteOriginals = requestDeleteOriginals,
                            onDismissBanner = vm::dismissStatusBanner,
                            onToggleCompatMode = { vm.setCompatMode(!state.compatMode) },
                            onToggleAutoSave = { vm.setAutoSaveToGallery(!state.autoSaveToGallery) },
                            onTargetFormatChanged = vm::setTargetFormat,
                            onShare = shareOutputs,
                        )
                        AppTab.Import -> ImportTabContent(
                            state = state,
                            isExpanded = showSideInspector,
                            isCompactHeight = isCompactHeight,
                            onPickPhotos = openPhotoPicker,
                            onPickFiles = openFilePicker,
                            onDropUris = { uris, onFinished -> vm.importUris(uris, onFinished) },
                            onConvert = vm::convertImportQueue,
                            onCancelConversion = vm::cancelConversion,
                            onSelectItem = { id ->
                                vm.selectItem(id)
                                if (!showSideInspector) showMobileInspector = true
                            },
                            onRetryItem = { id -> vm.retryItem(id, isGallery = false) },
                            onRemoveItem = vm::removeImportItem,
                            onRemoveCompleted = vm::removeCompletedImports,
                            onClearQueue = vm::clearAllImports,
                            onRetryFailed = vm::retryFailedItems,
                            onDismissBanner = vm::dismissStatusBanner,
                            onToggleCompatMode = { vm.setCompatMode(!state.compatMode) },
                            onToggleAutoSave = { vm.setAutoSaveToGallery(!state.autoSaveToGallery) },
                            onTargetFormatChanged = vm::setTargetFormat,
                            onShare = shareOutputs,
                        )
                    }
                }
            }
        }

        if (!showSideInspector && showMobileInspector && state.selectedItem != null) {
            val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
            ModalBottomSheet(
                onDismissRequest = { showMobileInspector = false },
                sheetState = sheetState,
            ) {
                InspectorDetailPane(
                    item = state.selectedItem,
                    targetFormat = state.targetFormat,
                    isProcessing = state.isProcessing,
                    onRetry = { id -> vm.retryItem(id, isGallery = state.activeTab == AppTab.Gallery) },
                    onShare = shareOutputs,
                    modifier = Modifier.padding(bottom = 24.dp)
                )
            }
        }
    }
}

