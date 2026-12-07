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


@Composable
internal fun ImportTabContent(
    state: LivmoUiState,
    isExpanded: Boolean,
    isCompactHeight: Boolean,
    onPickPhotos: () -> Unit,
    onPickFiles: () -> Unit,
    onDropUris: (List<Uri>, () -> Unit) -> Unit,
    onConvert: () -> Unit,
    onCancelConversion: () -> Unit,
    onSelectItem: (String) -> Unit,
    onRetryItem: (String) -> Unit,
    onRemoveItem: (String) -> Unit,
    onRemoveCompleted: () -> Unit,
    onClearQueue: () -> Unit,
    onRetryFailed: () -> Unit,
    onDismissBanner: () -> Unit,
    onToggleCompatMode: () -> Unit,
    onToggleAutoSave: () -> Unit,
    onTargetFormatChanged: (TargetFormat) -> Unit,
    onShare: (List<String>) -> Unit,
) {
    val context = LocalContext.current
    val isZh = LocalConfiguration.current.locales[0]?.language?.startsWith("zh") == true
    var isDropTargeted by remember { mutableStateOf(false) }
    val dropTarget = remember(onDropUris, context) {
        object : DragAndDropTarget {
            override fun onEntered(event: DragAndDropEvent) {
                isDropTargeted = true
            }

            override fun onExited(event: DragAndDropEvent) {
                isDropTargeted = false
            }

            override fun onEnded(event: DragAndDropEvent) {
                isDropTargeted = false
            }

            override fun onDrop(event: DragAndDropEvent): Boolean {
                isDropTargeted = false
                val dragEvent = event.toAndroidDragEvent()
                val clipData = dragEvent.clipData ?: return false
                var actCtx: android.content.Context? = context
                while (actCtx is android.content.ContextWrapper && actCtx !is Activity) {
                    actCtx = actCtx.baseContext
                }
                val perms = (actCtx as? Activity)?.requestDragAndDropPermissions(dragEvent)
                val uris = buildList {
                    for (i in 0 until clipData.itemCount) {
                        clipData.getItemAt(i)?.uri?.let(::add)
                    }
                }
                if (uris.isEmpty()) {
                    perms?.release()
                    return false
                }
                onDropUris(uris) { perms?.release() }
                return true
            }
        }
    }

    val convertibleItems = state.importItems.filter { it.isConvertible && it.status != TaskStatus.Done }
    val convertibleCount = convertibleItems.size
    val hasRemovableCompleted = state.importItems.any { it.status == TaskStatus.Done || it.status == TaskStatus.Skipped }
    val allOutputFiles = remember(state.importItems) {
        state.importItems.flatMap { it.outputFiles }.distinct()
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .dragAndDropTarget(
                shouldStartDragAndDrop = { event ->
                    val desc = event.toAndroidDragEvent().clipDescription ?: return@dragAndDropTarget true
                    if (desc.mimeTypeCount == 0) return@dragAndDropTarget true
                    (0 until desc.mimeTypeCount).any { idx ->
                        val mime = desc.getMimeType(idx)
                        mime.startsWith("image/") ||
                            mime.startsWith("video/") ||
                            mime == "application/octet-stream" ||
                            mime == "*/*"
                    }
                },
                target = dropTarget,
            )
    ) {
        Row(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 16.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp)
        ) {
        if (isCompactHeight && !isExpanded) {
            Column(
                modifier = Modifier
                    .width(232.dp)
                    .fillMaxHeight()
                    .verticalScroll(rememberScrollState())
                    .padding(bottom = 8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                FilledTonalButton(
                    onClick = onPickPhotos,
                    modifier = Modifier.fillMaxWidth().height(42.dp)
                ) {
                    Icon(Icons.Rounded.PhotoLibrary, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(stringResource(R.string.pick_photos), maxLines = 1)
                }
                FilledTonalButton(
                    onClick = onPickFiles,
                    modifier = Modifier.fillMaxWidth().height(42.dp)
                ) {
                    Icon(Icons.Rounded.FolderOpen, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(stringResource(R.string.pick_files), maxLines = 1)
                }
                if (state.importItems.isNotEmpty() && !state.isProcessing) {
                    OutlinedButton(
                        onClick = onClearQueue,
                        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp),
                        modifier = Modifier.fillMaxWidth().height(36.dp)
                    ) {
                        Icon(Icons.Rounded.DeleteOutline, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(stringResource(R.string.clear_queue), maxLines = 1)
                    }
                }
                StatusBannerStrip(
                    statusBanner = state.statusBanner,
                    isError = state.statusBannerIsError,
                    showRetryFailed = state.lastFailedIds.isNotEmpty() && !state.isProcessing,
                    onRetryFailed = onRetryFailed,
                    onDismiss = onDismissBanner
                )
                Spacer(Modifier.weight(1f))
                ConversionBottomDock(
                    compatMode = state.compatMode,
                    autoSave = state.autoSaveToGallery,
                    targetFormat = state.targetFormat,
                    targetItems = convertibleItems,
                    convertibleCount = convertibleCount,
                    isProcessing = state.isProcessing,
                    done = state.convertDone,
                    total = state.convertTotal,
                    shareOutputs = allOutputFiles,
                    showIdleHint = false,
                    compact = true,
                    onToggleCompatMode = onToggleCompatMode,
                    onToggleAutoSave = onToggleAutoSave,
                    onTargetFormatChanged = onTargetFormatChanged,
                    onConvert = onConvert,
                    onCancel = onCancelConversion,
                    onShare = onShare,
                )
            }
            ImportQueueArea(
                state = state,
                isCompactHeight = true,
                onSelectItem = onSelectItem,
                onRetryItem = onRetryItem,
                onRemoveItem = onRemoveItem,
                modifier = Modifier
                    .weight(1f)
                    .fillMaxHeight()
                    .padding(bottom = 8.dp)
            )
        } else {
            Column(
                modifier = Modifier
                    .weight(1.1f)
                    .fillMaxHeight(),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    FilledTonalButton(
                        onClick = onPickPhotos,
                        modifier = Modifier.weight(1f).height(46.dp)
                    ) {
                        Icon(Icons.Rounded.PhotoLibrary, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(stringResource(R.string.pick_photos), maxLines = 1)
                    }
                    FilledTonalButton(
                        onClick = onPickFiles,
                        modifier = Modifier.weight(1f).height(46.dp)
                    ) {
                        Icon(Icons.Rounded.FolderOpen, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(stringResource(R.string.pick_files), maxLines = 1)
                    }
                }

                StatusBannerStrip(
                    statusBanner = state.statusBanner,
                    isError = state.statusBannerIsError,
                    showRetryFailed = state.lastFailedIds.isNotEmpty() && !state.isProcessing,
                    onRetryFailed = onRetryFailed,
                    onDismiss = onDismissBanner
                )

                if (state.importItems.isNotEmpty()) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            text = if (convertibleCount == 0) {
                                stringResource(R.string.import_queue_summary_zero, state.importItems.size)
                            } else {
                                stringResource(R.string.import_queue_summary_ready, state.importItems.size, convertibleCount)
                            },
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f).padding(end = 8.dp)
                        )
                        if (!state.isProcessing) {
                            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                if (hasRemovableCompleted && convertibleCount > 0) {
                                    TextButton(
                                        onClick = onRemoveCompleted,
                                        contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp),
                                        modifier = Modifier.height(30.dp)
                                    ) {
                                        Text(
                                            stringResource(R.string.remove_done),
                                            style = MaterialTheme.typography.labelMedium,
                                            maxLines = 1
                                        )
                                    }
                                }
                                TextButton(
                                    onClick = onClearQueue,
                                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp),
                                    modifier = Modifier.height(30.dp)
                                ) {
                                    Icon(Icons.Rounded.DeleteOutline, contentDescription = null, modifier = Modifier.size(15.dp))
                                    Spacer(Modifier.width(3.dp))
                                    Text(
                                        stringResource(R.string.clear_queue),
                                        style = MaterialTheme.typography.labelMedium,
                                        maxLines = 1
                                    )
                                }
                            }
                        }
                    }
                }

                Box(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth()
                ) {
                    ImportQueueArea(
                        state = state,
                        isCompactHeight = false,
                        bottomReserveDp = 138,
                        onSelectItem = onSelectItem,
                        onRetryItem = onRetryItem,
                        onRemoveItem = onRemoveItem,
                        modifier = Modifier.fillMaxSize()
                    )

                    ConversionBottomDock(
                        compatMode = state.compatMode,
                        autoSave = state.autoSaveToGallery,
                        targetFormat = state.targetFormat,
                        targetItems = convertibleItems,
                        convertibleCount = convertibleCount,
                        isProcessing = state.isProcessing,
                        done = state.convertDone,
                        total = state.convertTotal,
                        shareOutputs = allOutputFiles,
                        showIdleHint = false,
                        compact = false,
                        floating = true,
                        onToggleCompatMode = onToggleCompatMode,
                        onToggleAutoSave = onToggleAutoSave,
                        onTargetFormatChanged = onTargetFormatChanged,
                        onConvert = onConvert,
                        onCancel = onCancelConversion,
                        onShare = onShare,
                        modifier = Modifier
                            .align(Alignment.BottomCenter)
                            .padding(bottom = 10.dp)
                    )
                }
            }
        }

        if (isExpanded) {
            Surface(
                modifier = Modifier
                    .weight(0.9f)
                    .fillMaxHeight()
                    .padding(bottom = 12.dp),
                shape = MaterialTheme.shapes.extraLarge,
                color = MaterialTheme.colorScheme.surfaceContainerLow,
                tonalElevation = 2.dp
            ) {
                InspectorDetailPane(
                    item = state.selectedItem,
                    targetFormat = state.targetFormat,
                    isProcessing = state.isProcessing,
                    onRetry = onRetryItem,
                    onShare = onShare
                )
            }
        }
    }

        if (isDropTargeted) {
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .fillMaxSize()
                    .padding(12.dp)
                    .clip(MaterialTheme.shapes.extraLarge)
                    .background(MaterialTheme.colorScheme.primary.copy(alpha = 0.08f))
                    .border(
                        width = 2.dp,
                        color = MaterialTheme.colorScheme.primary,
                        shape = MaterialTheme.shapes.extraLarge
                    )
            ) {
                Surface(
                    shape = CircleShape,
                    color = MaterialTheme.colorScheme.surfaceContainerHigh,
                    shadowElevation = 4.dp
                ) {
                    Text(
                        text = if (isZh) "松开以导入照片或视频" else "Drop photos or videos to import",
                        style = MaterialTheme.typography.titleMedium,
                        color = MaterialTheme.colorScheme.primary,
                        modifier = Modifier.padding(horizontal = 20.dp, vertical = 10.dp)
                    )
                }
            }
        }
    }
}

@Composable
private fun ImportQueueArea(
    state: LivmoUiState,
    isCompactHeight: Boolean,
    bottomReserveDp: Int = 12,
    onSelectItem: (String) -> Unit,
    onRetryItem: (String) -> Unit,
    onRemoveItem: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    if (state.importItems.isEmpty()) {
        Surface(
            modifier = modifier.padding(bottom = bottomReserveDp.dp),
            shape = MaterialTheme.shapes.large,
            color = MaterialTheme.colorScheme.surfaceContainerLow
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .padding(if (isCompactHeight) 20.dp else 24.dp),
                verticalArrangement = Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                Box(
                    modifier = Modifier
                        .size(if (isCompactHeight) 48.dp else 60.dp)
                        .clip(CircleShape)
                        .background(MaterialTheme.colorScheme.primaryContainer),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(
                        painter = painterResource(R.drawable.ic_livmo_mark),
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.onPrimaryContainer,
                        modifier = Modifier.size(if (isCompactHeight) 26.dp else 32.dp)
                    )
                }
                Spacer(Modifier.height(if (isCompactHeight) 10.dp else 14.dp))
                Text(
                    text = stringResource(R.string.empty_title),
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Bold
                )
                Spacer(Modifier.height(6.dp))
                Text(
                    text = stringResource(R.string.empty_desc),
                    style = if (isCompactHeight) MaterialTheme.typography.bodySmall else MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        }
    } else {
        LazyColumn(
            modifier = modifier,
            verticalArrangement = Arrangement.spacedBy(8.dp),
            contentPadding = PaddingValues(bottom = bottomReserveDp.dp)
        ) {
            items(state.importItems, key = { it.id }) { item ->
                val selected = item.id == state.selectedItemId
                Card(
                    shape = MaterialTheme.shapes.medium,
                    colors = CardDefaults.cardColors(
                        containerColor = if (selected) {
                            MaterialTheme.colorScheme.secondaryContainer
                        } else {
                            MaterialTheme.colorScheme.surfaceContainer
                        }
                    ),
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { onSelectItem(item.id) }
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 14.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        ImportLeadingThumbnail(item = item)
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = item.displayName,
                                style = MaterialTheme.typography.titleSmall,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            val subtitle = item.message ?: kindSummary(item)
                            Text(
                                text = subtitle,
                                style = MaterialTheme.typography.bodySmall,
                                color = if (item.status == TaskStatus.Failed) {
                                    MaterialTheme.colorScheme.error
                                } else {
                                    MaterialTheme.colorScheme.onSurfaceVariant
                                },
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                        if (item.status == TaskStatus.Failed && item.isConvertible && !state.isProcessing) {
                            IconButton(onClick = { onRetryItem(item.id) }) {
                                Icon(
                                    imageVector = Icons.Rounded.Refresh,
                                    contentDescription = stringResource(R.string.retry),
                                    tint = MaterialTheme.colorScheme.primary
                                )
                            }
                        }
                        IconButton(onClick = { onRemoveItem(item.id) }) {
                            Icon(
                                imageVector = Icons.Rounded.DeleteOutline,
                                contentDescription = "Remove"
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ImportLeadingThumbnail(item: MediaTaskItem) {
    val thumb = rememberTaskThumbnail(item, sizePx = 160)
    if (thumb == null) {
        StatusLeadingIcon(item.status, item.report.kind)
        return
    }
    Box(
        modifier = Modifier
            .size(48.dp)
            .clip(MaterialTheme.shapes.small)
            .background(MaterialTheme.colorScheme.surfaceVariant)
    ) {
        Image(
            bitmap = thumb.asImageBitmap(),
            contentDescription = item.displayName,
            contentScale = ContentScale.Crop,
            modifier = Modifier.fillMaxSize()
        )
        when (item.status) {
            TaskStatus.Converting -> {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(Color.Black.copy(alpha = 0.4f)),
                    contentAlignment = Alignment.Center
                ) {
                    CircularProgressIndicator(
                        modifier = Modifier.size(20.dp),
                        strokeWidth = 2.dp,
                        color = Color.White
                    )
                }
            }
            TaskStatus.Done -> {
                Icon(
                    imageVector = Icons.Rounded.CheckCircle,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.primary,
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(2.dp)
                        .size(18.dp)
                        .background(Color.White, CircleShape)
                )
            }
            TaskStatus.Failed -> {
                Icon(
                    imageVector = Icons.Rounded.ErrorOutline,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.error,
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(2.dp)
                        .size(18.dp)
                        .background(Color.White, CircleShape)
                )
            }
            else -> Unit
        }
    }
}

@Composable
private fun StatusLeadingIcon(status: TaskStatus, kind: FfiMediaKind) {
    val bg = when (status) {
        TaskStatus.Done -> MaterialTheme.colorScheme.primaryContainer
        TaskStatus.Failed -> MaterialTheme.colorScheme.errorContainer
        else -> MaterialTheme.colorScheme.surfaceVariant
    }
    Box(
        modifier = Modifier
            .size(40.dp)
            .clip(MaterialTheme.shapes.small)
            .background(bg),
        contentAlignment = Alignment.Center
    ) {
        when (status) {
            TaskStatus.Converting -> CircularProgressIndicator(modifier = Modifier.size(20.dp), strokeWidth = 2.dp)
            TaskStatus.Done -> Icon(Icons.Rounded.CheckCircle, contentDescription = null, tint = MaterialTheme.colorScheme.primary)
            TaskStatus.Failed -> Icon(Icons.Rounded.ErrorOutline, contentDescription = null, tint = MaterialTheme.colorScheme.error)
            else -> Icon(
                imageVector = if (kind == FfiMediaKind.MOTION_PHOTO) Icons.Rounded.Movie else Icons.Rounded.PhotoLibrary,
                contentDescription = null
            )
        }
    }
}

