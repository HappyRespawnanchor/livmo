package com.livmo.app.ui

import android.content.Context
import android.graphics.BitmapFactory
import android.graphics.Matrix
import android.graphics.SurfaceTexture
import android.media.ExifInterface
import android.media.MediaPlayer
import android.net.Uri
import android.os.Build
import android.view.Surface
import android.view.TextureView
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material.icons.rounded.WbSunny
import androidx.compose.material3.AssistChip
import androidx.compose.material3.AssistChipDefaults
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.livmo.app.R
import com.livmo.app.data.TargetFormat
import com.livmo.app.media.GalleryStorage
import com.livmo.app.viewmodel.MediaTaskItem
import com.livmo.app.viewmodel.TaskStatus
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.livmo_ffi.FfiMediaKind
import java.io.File
import java.io.RandomAccessFile
import java.util.Locale

@Composable
internal fun InspectorDetailPane(
    item: MediaTaskItem?,
    targetFormat: TargetFormat = TargetFormat.Auto,
    isProcessing: Boolean = false,
    onRetry: (String) -> Unit,
    onShare: (List<String>) -> Unit,
    modifier: Modifier = Modifier,
) {
    if (item == null) {
        Box(
            modifier = modifier.fillMaxSize().padding(24.dp),
            contentAlignment = Alignment.Center
        ) {
            Text(
                text = stringResource(R.string.inspector_empty),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }
        return
    }

    val context = LocalContext.current
    val currentLocale = LocalConfiguration.current.locales[0] ?: Locale.getDefault()
    val isZh = currentLocale.language.startsWith("zh")
    val hdrSupported = Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE
    val assetDetails by produceState<AndroidAssetDetails?>(initialValue = null, item.id) {
        value = withContext(Dispatchers.IO) { loadAndroidAssetDetails(context, item) }
    }
    val hasHdrGainMap = assetDetails?.hasHdrGainMap == true
    val resolvedVideoSize = item.report.videoLength ?: assetDetails?.pairedVideoSize

    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        Text(text = item.displayName, style = MaterialTheme.typography.titleLarge)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AssistChip(onClick = {}, label = { Text(friendlyKindLabel(item, isZh)) })
            item.report.imageFormat?.let { fmt ->
                AssistChip(onClick = {}, label = { Text(fmt.uppercase()) })
            }
            if (hasHdrGainMap) {
                val hdrTint = if (hdrSupported) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.error
                AssistChip(
                    onClick = {},
                    leadingIcon = {
                        Icon(
                            imageVector = Icons.Rounded.WbSunny,
                            contentDescription = null,
                            tint = hdrTint,
                            modifier = Modifier.size(16.dp)
                        )
                    },
                    label = { Text("HDR", color = hdrTint) },
                    colors = AssistChipDefaults.assistChipColors(
                        containerColor = hdrTint.copy(alpha = 0.12f)
                    ),
                    border = null
                )
            }
        }

        if (item.isMotionPhoto || item.isLivePhoto || item.isVivoLivePair) {
            DynamicPreviewCard(item = item)
        }

        MetaRow(if (isZh) "照片大小" else "Photo Size", formatSize(item.report.fileSize))
        assetDetails?.let { d ->
            if (d.pixelWidth > 0 && d.pixelHeight > 0) {
                MetaRow(if (isZh) "分辨率" else "Resolution", "${d.pixelWidth} × ${d.pixelHeight}")
            }
        }
        if (hasHdrGainMap) {
            MetaRow(
                if (isZh) "HDR 光影" else "HDR GainMap",
                when {
                    isZh && hdrSupported -> "转换可保留"
                    isZh -> "当前系统将退回 SDR"
                    hdrSupported -> "Preserved on convert"
                    else -> "Falls back to SDR (< Android 14)"
                }
            )
        }
        resolvedVideoSize?.takeIf { it > 0u }?.let {
            MetaRow(
                if (item.isMotionPhoto) {
                    if (isZh) "内嵌视频大小" else "Embedded Video"
                } else {
                    if (isZh) "配对视频大小" else "Paired Video Size"
                },
                formatSize(it)
            )
        }
        item.report.presentationTimestampUs?.let {
            MetaRow(if (isZh) "封面时间点" else "Cover Frame", "${it / 1000} ms")
        }
        val pairedDisplay = item.pairedVideoPath?.let { File(it).name } ?: item.pairedVideoUri?.lastPathSegment
        pairedDisplay?.let {
            MetaRow(if (isZh) "配对视频" else "Paired Video", it)
        }
        assetDetails?.dateTakenMs?.takeIf { it > 0L }?.let { ts ->
            val formatted = remember(ts, currentLocale) {
                java.text.DateFormat.getDateTimeInstance(
                    java.text.DateFormat.MEDIUM,
                    java.text.DateFormat.SHORT,
                    currentLocale
                ).format(java.util.Date(ts))
            }
            MetaRow(if (isZh) "拍摄时间" else "Captured", formatted)
        }
        item.message?.let {
            MetaRow(if (isZh) "状态说明" else "Status", it)
        }

        if (item.status == TaskStatus.Failed && item.isConvertible) {
            OutlinedButton(
                onClick = { onRetry(item.id) },
                modifier = Modifier.fillMaxWidth()
            ) {
                Icon(Icons.Rounded.Refresh, contentDescription = null, modifier = Modifier.size(18.dp))
                Spacer(Modifier.width(8.dp))
                Text(stringResource(R.string.retry))
            }
        }

        if (item.outputFiles.isNotEmpty()) {
            HorizontalDivider()
            Text(if (isZh) "转换结果" else "Output Files", style = MaterialTheme.typography.titleMedium)
            item.outputFiles.forEach { path ->
                Text(
                    text = "• ${File(path).name}",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.primary
                )
            }
            Button(
                onClick = { onShare(item.outputFiles) },
                modifier = Modifier.fillMaxWidth()
            ) {
                Icon(Icons.Rounded.Share, contentDescription = null, modifier = Modifier.size(18.dp))
                Spacer(Modifier.width(8.dp))
                Text(stringResource(R.string.share_output))
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun DynamicPreviewCard(item: MediaTaskItem) {
    val context = LocalContext.current
    var wantsPlay by remember(item.id) { mutableStateOf(false) }
    var videoReady by remember(item.id) { mutableStateOf(false) }
    val coverBitmap = rememberTaskThumbnail(item, sizePx = 640)
    val previewAspectRatio = remember(coverBitmap) {
        if (coverBitmap != null && coverBitmap.height > 0) {
            (coverBitmap.width.toFloat() / coverBitmap.height.toFloat()).coerceIn(0.68f, 1.85f)
        } else {
            4f / 3f
        }
    }
    val previewUri by produceState<Uri?>(initialValue = null, item.id, wantsPlay) {
        if (wantsPlay) {
            value = withContext(Dispatchers.IO) { resolvePreviewVideoUri(context, item) }
        } else {
            value = null
        }
    }
    val isZh = LocalConfiguration.current.locales[0]?.language?.startsWith("zh") == true
    val videoAlpha by animateFloatAsState(
        targetValue = if (wantsPlay && videoReady) 1f else 0f,
        animationSpec = tween(durationMillis = 160),
        label = "previewVideoAlpha"
    )

    BoxWithConstraints(
        contentAlignment = Alignment.Center,
        modifier = Modifier.fillMaxWidth()
    ) {
        val maxH = 260.dp
        val targetW = minOf(maxWidth, maxH * previewAspectRatio)
        val targetH = targetW / previewAspectRatio

        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier
                .size(width = targetW, height = targetH)
                .clip(MaterialTheme.shapes.large)
                .background(MaterialTheme.colorScheme.surfaceContainerHighest)
                .combinedClickable(
                    onClick = {
                        if (wantsPlay) {
                            wantsPlay = false
                            videoReady = false
                        } else {
                            wantsPlay = true
                        }
                    },
                    onLongClick = {
                        if (!wantsPlay) wantsPlay = true
                    }
                )
        ) {
            if (coverBitmap != null) {
                Image(
                    bitmap = coverBitmap.asImageBitmap(),
                    contentDescription = item.displayName,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize()
                )
            }

            val uri = previewUri
            if (wantsPlay && uri != null) {
                SeamlessLoopingVideoSurface(
                    uri = uri,
                    onFirstFrameRendered = { videoReady = true },
                    modifier = Modifier
                        .fillMaxSize()
                        .alpha(videoAlpha)
                )
            }

            if (!wantsPlay || !videoReady) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(Color.Black.copy(alpha = if (coverBitmap == null) 0.08f else 0.22f))
                )
                Column(
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    if (wantsPlay) {
                        CircularProgressIndicator(
                            color = Color.White,
                            modifier = Modifier.size(28.dp)
                        )
                    } else {
                        Surface(
                            shape = CircleShape,
                            color = Color.Black.copy(alpha = 0.55f)
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.PlayArrow,
                                contentDescription = stringResource(R.string.preview_play),
                                tint = Color.White,
                                modifier = Modifier.padding(10.dp).size(28.dp)
                            )
                        }
                        Surface(
                            shape = CircleShape,
                            color = Color.Black.copy(alpha = 0.48f)
                        ) {
                            Text(
                                text = if (isZh) "点击或长按播放动态" else "Tap or hold to play",
                                style = MaterialTheme.typography.labelMedium,
                                color = Color.White,
                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp)
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun SeamlessLoopingVideoSurface(
    uri: Uri,
    onFirstFrameRendered: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val playerHolder = remember(uri) { arrayOfNulls<MediaPlayer>(1) }
    val surfaceHolder = remember(uri) { arrayOfNulls<Surface>(1) }
    val isPreparedHolder = remember(uri) { booleanArrayOf(false) }
    val videoSize = remember(uri) { intArrayOf(0, 0) }
    var textureViewRef by remember(uri) { mutableStateOf<TextureView?>(null) }

    fun releasePlayerAndSurface() {
        isPreparedHolder[0] = false
        playerHolder[0]?.let { mp ->
            runCatching { mp.stop() }
            runCatching { mp.release() }
        }
        playerHolder[0] = null
        surfaceHolder[0]?.let { s ->
            runCatching { s.release() }
        }
        surfaceHolder[0] = null
    }

    fun applyCenterCrop(tv: TextureView) {
        val vw = videoSize[0].toFloat()
        val vh = videoSize[1].toFloat()
        val tw = tv.width.toFloat()
        val th = tv.height.toFloat()
        if (vw <= 0f || vh <= 0f || tw <= 0f || th <= 0f) return
        val scale = maxOf(tw / vw, th / vh)
        val sx = (vw * scale) / tw
        val sy = (vh * scale) / th
        val matrix = Matrix().apply {
            setScale(sx, sy, tw / 2f, th / 2f)
        }
        tv.setTransform(matrix)
    }

    DisposableEffect(uri, lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            val mp = playerHolder[0] ?: return@LifecycleEventObserver
            if (!isPreparedHolder[0]) return@LifecycleEventObserver
            when (event) {
                Lifecycle.Event.ON_PAUSE, Lifecycle.Event.ON_STOP -> {
                    runCatching {
                        if (mp.isPlaying) mp.pause()
                    }
                }
                Lifecycle.Event.ON_RESUME -> {
                    runCatching {
                        if (!mp.isPlaying) mp.start()
                    }
                }
                else -> Unit
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose {
            lifecycleOwner.lifecycle.removeObserver(observer)
            releasePlayerAndSurface()
        }
    }

    AndroidView(
        factory = { ctx ->
            TextureView(ctx).apply {
                val tv = this
                textureViewRef = tv
                isOpaque = false
                surfaceTextureListener = object : TextureView.SurfaceTextureListener {
                    override fun onSurfaceTextureAvailable(st: SurfaceTexture, w: Int, h: Int) {
                        releasePlayerAndSurface()
                        val surface = Surface(st)
                        surfaceHolder[0] = surface
                        val mp = MediaPlayer()
                        val started = runCatching {
                            mp.setDataSource(context, uri)
                            mp.setSurface(surface)
                            mp.isLooping = true
                            mp.setOnVideoSizeChangedListener { _, width, height ->
                                videoSize[0] = width
                                videoSize[1] = height
                                applyCenterCrop(tv)
                            }
                            mp.setOnInfoListener { _, what, _ ->
                                if (what == MediaPlayer.MEDIA_INFO_VIDEO_RENDERING_START) {
                                    onFirstFrameRendered()
                                }
                                false
                            }
                            mp.setOnErrorListener { _, _, _ ->
                                releasePlayerAndSurface()
                                onFirstFrameRendered()
                                true
                            }
                            mp.setOnPreparedListener { prepared ->
                                isPreparedHolder[0] = true
                                videoSize[0] = prepared.videoWidth
                                videoSize[1] = prepared.videoHeight
                                applyCenterCrop(tv)
                                if (lifecycleOwner.lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)) {
                                    prepared.start()
                                }
                                onFirstFrameRendered()
                            }
                            mp.prepareAsync()
                        }
                        if (started.isSuccess) {
                            playerHolder[0] = mp
                        } else {
                            runCatching { mp.release() }
                            releasePlayerAndSurface()
                            onFirstFrameRendered()
                        }
                    }

                    override fun onSurfaceTextureSizeChanged(st: SurfaceTexture, w: Int, h: Int) {
                        applyCenterCrop(tv)
                    }

                    override fun onSurfaceTextureDestroyed(st: SurfaceTexture): Boolean {
                        releasePlayerAndSurface()
                        return true
                    }

                    override fun onSurfaceTextureUpdated(st: SurfaceTexture) = Unit
                }
            }
        },
        update = { tv ->
            textureViewRef = tv
            applyCenterCrop(tv)
        },
        modifier = modifier
    )
}

private data class AndroidAssetDetails(
    val pixelWidth: Int,
    val pixelHeight: Int,
    val dateTakenMs: Long?,
    val pairedVideoSize: ULong?,
    val hasHdrGainMap: Boolean,
)

private fun loadAndroidAssetDetails(context: Context, item: MediaTaskItem): AndroidAssetDetails {
    var width = 0
    var height = 0
    runCatching {
        val opts = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        val orientation: Int = when {
            item.inputPath.isNotEmpty() && File(item.inputPath).canRead() -> {
                BitmapFactory.decodeFile(item.inputPath, opts)
                runCatching {
                    ExifInterface(item.inputPath).getAttributeInt(
                        ExifInterface.TAG_ORIENTATION,
                        ExifInterface.ORIENTATION_NORMAL
                    )
                }.getOrDefault(ExifInterface.ORIENTATION_NORMAL)
            }
            item.contentUri != null -> {
                GalleryStorage.openOriginalInputStream(context, item.contentUri)?.use {
                    BitmapFactory.decodeStream(it, null, opts)
                }
                runCatching {
                    GalleryStorage.openOriginalInputStream(context, item.contentUri)?.use {
                        ExifInterface(it).getAttributeInt(
                            ExifInterface.TAG_ORIENTATION,
                            ExifInterface.ORIENTATION_NORMAL
                        )
                    } ?: ExifInterface.ORIENTATION_NORMAL
                }.getOrDefault(ExifInterface.ORIENTATION_NORMAL)
            }
            else -> ExifInterface.ORIENTATION_NORMAL
        }
        val swapped = orientation == ExifInterface.ORIENTATION_ROTATE_90 ||
            orientation == ExifInterface.ORIENTATION_ROTATE_270 ||
            orientation == ExifInterface.ORIENTATION_TRANSPOSE ||
            orientation == ExifInterface.ORIENTATION_TRANSVERSE
        if (opts.outWidth > 0 && opts.outHeight > 0) {
            width = if (swapped) opts.outHeight else opts.outWidth
            height = if (swapped) opts.outWidth else opts.outHeight
        }
    }

    val dateTakenMs = GalleryStorage.resolveDateTakenMs(
        context,
        item.contentUri,
        item.inputPath.takeIf { it.isNotEmpty() }
    )

    val pairedSize: ULong? = runCatching {
        when {
            !item.pairedVideoPath.isNullOrEmpty() && File(item.pairedVideoPath).canRead() ->
                File(item.pairedVideoPath).length().takeIf { it > 0L }?.toULong()
            item.pairedVideoUri != null ->
                context.contentResolver.openAssetFileDescriptor(item.pairedVideoUri, "r")?.use { afd ->
                    afd.length.takeIf { it > 0L }?.toULong()
                }
            else -> null
        }
    }.getOrNull()

    val hasHdr = detectItemHdrGainMap(context, item)
    return AndroidAssetDetails(
        pixelWidth = width,
        pixelHeight = height,
        dateTakenMs = dateTakenMs,
        pairedVideoSize = pairedSize,
        hasHdrGainMap = hasHdr,
    )
}

private fun readUpTo(input: java.io.InputStream, maxBytes: Int): ByteArray {
    val out = java.io.ByteArrayOutputStream(minOf(maxBytes, 32 * 1024))
    val buf = ByteArray(16 * 1024)
    var remaining = maxBytes
    while (remaining > 0) {
        val n = input.read(buf, 0, minOf(buf.size, remaining))
        if (n <= 0) break
        out.write(buf, 0, n)
        remaining -= n
    }
    return out.toByteArray()
}

private fun detectItemHdrGainMap(context: Context, item: MediaTaskItem): Boolean {
    return runCatching {
        val bytes = when {
            item.inputPath.isNotEmpty() && File(item.inputPath).canRead() -> {
                File(item.inputPath).inputStream().use { readUpTo(it, 256 * 1024) }
            }
            item.contentUri != null -> {
                GalleryStorage.openOriginalInputStream(context, item.contentUri)?.use { readUpTo(it, 256 * 1024) }
            }
            else -> null
        } ?: return false
        val text = String(bytes, Charsets.ISO_8859_1).lowercase(Locale.ROOT)
        text.contains("hdrgainmap") || text.contains("hdrgm") || text.contains("tmap") || text.contains("hdr-gain-map")
    }.getOrDefault(false)
}

private fun extractRangeToFile(src: File, startOffset: Long, length: Long, dest: File): Boolean {
    if (startOffset < 0L || length <= 0L || startOffset + length > src.length()) return false
    RandomAccessFile(src, "r").use { raf ->
        raf.seek(startOffset)
        dest.outputStream().use { out ->
            val buf = ByteArray(16 * 1024)
            var remaining = length
            while (remaining > 0) {
                val read = raf.read(buf, 0, minOf(buf.size.toLong(), remaining).toInt())
                if (read <= 0) break
                out.write(buf, 0, read)
                remaining -= read
            }
        }
    }
    return dest.length() == length
}

private fun resolvePreviewVideoUri(context: Context, item: MediaTaskItem): Uri? {
    item.pairedVideoPath?.let { path ->
        val f = File(path)
        if (f.canRead()) return Uri.fromFile(f)
    }
    item.pairedVideoUri?.let { return it }

    val previewCacheDir = File(File(context.cacheDir, "livmo_work"), "preview_cache").apply { mkdirs() }
    val outFile = File(previewCacheDir, "preview_v3_${item.id.hashCode()}.mp4")
    if (outFile.exists() && outFile.length() > 128L) {
        return Uri.fromFile(outFile)
    }

    if (item.inputPath.isNotEmpty()) {
        val src = File(item.inputPath)
        if (src.canRead()) {
            val ok = runCatching {
                uniffi.livmo_ffi.extractMotionVideo(src.absolutePath, outFile.absolutePath)
                outFile.exists() && outFile.length() > 0L
            }.getOrDefault(false)
            if (ok) return Uri.fromFile(outFile)
            outFile.delete()
        }
    }

    item.contentUri?.let { uri ->
        val tmpInput = File(previewCacheDir, "preview_src_${item.id.hashCode()}")
        try {
            GalleryStorage.openOriginalInputStream(context, uri)?.use { input ->
                tmpInput.outputStream().use { output -> input.copyTo(output) }
            }
            if (tmpInput.length() > 0L) {
                val ok = runCatching {
                    uniffi.livmo_ffi.extractMotionVideo(tmpInput.absolutePath, outFile.absolutePath)
                    outFile.exists() && outFile.length() > 0L
                }.getOrDefault(false)
                if (ok) return Uri.fromFile(outFile)
                outFile.delete()
            }
        } catch (_: Throwable) {
            outFile.delete()
        } finally {
            tmpInput.delete()
        }
    }
    return null
}

@Composable
private fun MetaRow(label: String, value: String) {
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant
        )
        Text(
            text = value,
            style = MaterialTheme.typography.bodyMedium,
            fontWeight = FontWeight.Medium
        )
    }
}

internal fun formatSize(bytes: ULong): String {
    val kb = bytes.toDouble() / 1024.0
    return if (kb >= 1024.0) {
        String.format(Locale.US, "%.2f MB", kb / 1024.0)
    } else {
        "${bytes / 1024u} KB"
    }
}

internal fun friendlyKindLabel(item: MediaTaskItem, isZh: Boolean): String {
    return when {
        item.isHuaweiLive -> if (isZh) "华为动态照片" else "Huawei Dynamic"
        item.isVivoLivePair -> if (isZh) "旧版 vivo 动态" else "vivo Live (Legacy)"
        item.isVivoLive -> if (isZh) "新版 vivo 动态" else "vivo Live (New)"
        item.isMotionPhoto -> if (isZh) "谷歌动态照片" else "Google Motion"
        item.isLivePhoto -> if (isZh) "苹果实况照片" else "Apple Live"
        item.report.kind == FfiMediaKind.LIVE_PHOTO_VIDEO || item.report.kind == FfiMediaKind.VIDEO ->
            if (isZh) "视频" else "Video"
        else -> if (isZh) "普通照片" else "Still Photo"
    }
}

@Composable
internal fun kindSummary(item: MediaTaskItem): String {
    val isZh = LocalConfiguration.current.locales[0]?.language?.startsWith("zh") == true
    return when {
        item.isHuaweiLive -> if (isZh) "华为动态照片 · 可无损互转" else "Huawei Dynamic Photo · Ready"
        item.isVivoLivePair -> if (isZh) "旧版 vivo 动态（照片+视频）· 可无损互转" else "vivo Live (Legacy) · Ready"
        item.isVivoLive -> if (isZh) "新版 vivo 动态 · 可无损互转" else "vivo Live (New) · Ready"
        item.isMotionPhoto -> if (isZh) "谷歌动态照片 · 可无损互转" else "Google Motion Photo · Ready"
        item.isLivePhoto -> {
            val pairedName = item.pairedVideoPath?.let { File(it).name }
                ?: item.pairedVideoUri?.lastPathSegment
                ?: ".mov"
            if (isZh) "苹果实况照片（已配对 $pairedName）" else "Apple Live Photo (paired $pairedName)"
        }
        else -> if (isZh) "普通照片" else "Still Photo"
    }
}
