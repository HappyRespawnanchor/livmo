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


@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun GalleryTabContent(
    state: LivmoUiState,
    isExpanded: Boolean,
    isCompactHeight: Boolean,
    onRequestPermission: () -> Unit,
    onRefreshGallery: () -> Unit,
    onSwitchToImport: () -> Unit,
    onFilterChanged: (GalleryFilter) -> Unit,
    onSetSelectionMode: (Boolean) -> Unit,
    onToggleSelect: (MediaTaskItem) -> Unit,
    onSelectSingle: (MediaTaskItem) -> Unit,
    onRangeSelect: (List<String>, String, String, Boolean, Map<String, Boolean>) -> Unit,
    onToggleSelectAll: () -> Unit,
    onInspect: (MediaTaskItem) -> Unit,
    onConvertSelected: () -> Unit,
    onCancelConversion: () -> Unit,
    onRetryItem: (String) -> Unit,
    onRetryFailed: () -> Unit,
    onDeleteOriginals: () -> Unit = {},
    onDismissBanner: () -> Unit,
    onToggleCompatMode: () -> Unit,
    onToggleAutoSave: () -> Unit,
    onTargetFormatChanged: (TargetFormat) -> Unit,
    onShare: (List<String>) -> Unit,
) {
    val context = LocalContext.current
    val openSystemAppSettings = {
        val intent = Intent(
            Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
            Uri.fromParts("package", context.packageName, null)
        ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        context.startActivity(intent)
    }

    if (!state.hasGalleryPermission) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(if (isCompactHeight) 12.dp else 24.dp),
            contentAlignment = Alignment.Center
        ) {
            Card(
                shape = MaterialTheme.shapes.extraLarge,
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.surfaceContainerHigh
                ),
                modifier = Modifier.fillMaxWidth()
            ) {
                if (isCompactHeight) {
                    Column(
                        modifier = Modifier.padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp)
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(44.dp)
                                    .clip(CircleShape)
                                    .background(MaterialTheme.colorScheme.primaryContainer),
                                contentAlignment = Alignment.Center
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.Collections,
                                    contentDescription = null,
                                    tint = MaterialTheme.colorScheme.onPrimaryContainer,
                                    modifier = Modifier.size(22.dp)
                                )
                            }
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = stringResource(R.string.gallery_perm_title),
                                    style = MaterialTheme.typography.titleMedium,
                                    fontWeight = FontWeight.Bold
                                )
                                Text(
                                    text = stringResource(R.string.gallery_perm_desc),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            Button(
                                onClick = onRequestPermission,
                                modifier = Modifier.weight(1f)
                            ) {
                                Text(stringResource(R.string.gallery_grant_scan), maxLines = 1)
                            }
                            OutlinedButton(
                                onClick = onSwitchToImport,
                                modifier = Modifier.weight(1f)
                            ) {
                                Text(stringResource(R.string.gallery_go_import), maxLines = 1)
                            }
                        }
                        if (state.permissionDeniedOnce) {
                            TextButton(
                                onClick = openSystemAppSettings,
                                modifier = Modifier.align(Alignment.End)
                            ) {
                                Text(stringResource(R.string.open_app_settings))
                            }
                        }
                    }
                } else {
                    Column(
                        modifier = Modifier.padding(24.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(14.dp)
                    ) {
                        Box(
                            modifier = Modifier
                                .size(64.dp)
                                .clip(CircleShape)
                                .background(MaterialTheme.colorScheme.primaryContainer),
                            contentAlignment = Alignment.Center
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Collections,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.onPrimaryContainer,
                                modifier = Modifier.size(32.dp)
                            )
                        }
                        Text(
                            text = stringResource(R.string.gallery_perm_title),
                            style = MaterialTheme.typography.titleLarge,
                            fontWeight = FontWeight.Bold
                        )
                        Text(
                            text = stringResource(R.string.gallery_perm_desc),
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                        Button(
                            onClick = onRequestPermission,
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Text(stringResource(R.string.gallery_grant_scan))
                        }
                        if (state.permissionDeniedOnce) {
                            OutlinedButton(
                                onClick = openSystemAppSettings,
                                modifier = Modifier.fillMaxWidth()
                            ) {
                                Text(stringResource(R.string.open_app_settings))
                            }
                        }
                        TextButton(onClick = onSwitchToImport) {
                            Text(stringResource(R.string.gallery_go_import))
                        }
                    }
                }
            }
        }
        return
    }

    val selectedItems = state.currentList.filter { it.selected && it.isConvertible }
    val focusedConvertibleItem = if (!state.isGallerySelectionMode) {
        state.selectedItem?.takeIf { it.isConvertible }
    } else {
        null
    }
    val dockTargetItems = if (state.isGallerySelectionMode) selectedItems else listOfNotNull(focusedConvertibleItem)
    val dockConvertibleCount = dockTargetItems.size
    val onDockConvert: () -> Unit = {
        if (state.isGallerySelectionMode) {
            onConvertSelected()
        } else {
            focusedConvertibleItem?.let { onRetryItem(it.id) }
        }
    }
    val visibleConvertible = state.currentList.filter { it.isConvertible }
    val preferredVisible = visibleConvertible.filter { !it.alreadyMatchesTarget(state.targetFormat) }.ifEmpty { visibleConvertible }
    val allVisibleSelected = preferredVisible.isNotEmpty() && preferredVisible.all { it.selected }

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
                if (state.isPartialGalleryPermission) {
                    PartialAccessBanner(
                        onAddPhotos = onRequestPermission,
                        compact = true
                    )
                }
                GalleryFilterChipsColumn(
                    state = state,
                    onFilterChanged = onFilterChanged
                )
                if (visibleConvertible.isNotEmpty()) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        if (state.isGallerySelectionMode) {
                            OutlinedButton(
                                onClick = onToggleSelectAll,
                                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp),
                                modifier = Modifier.weight(1f).height(34.dp)
                            ) {
                                Text(
                                    stringResource(if (allVisibleSelected) R.string.deselect_all else R.string.select_all),
                                    style = MaterialTheme.typography.labelMedium,
                                    maxLines = 1
                                )
                            }
                            Button(
                                onClick = { onSetSelectionMode(false) },
                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                                modifier = Modifier.height(34.dp)
                            ) {
                                Text(stringResource(R.string.done_action), style = MaterialTheme.typography.labelMedium, maxLines = 1)
                            }
                        } else {
                            FilledTonalButton(
                                onClick = { onSetSelectionMode(true) },
                                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp),
                                modifier = Modifier.fillMaxWidth().height(34.dp)
                            ) {
                                Icon(Icons.Rounded.DoneAll, contentDescription = null, modifier = Modifier.size(16.dp))
                                Spacer(Modifier.width(6.dp))
                                Text(stringResource(R.string.select_mode), maxLines = 1)
                            }
                        }
                    }
                }
                StatusBannerStrip(
                    statusBanner = state.statusBanner,
                    isError = state.statusBannerIsError,
                    showRetryFailed = state.lastFailedIds.isNotEmpty() && !state.isProcessing,
                    onRetryFailed = onRetryFailed,
                    showDeleteOriginals = state.lastConvertedOriginalUris.isNotEmpty() && !state.isProcessing,
                    onDeleteOriginals = onDeleteOriginals,
                    onDismiss = onDismissBanner
                )
                Spacer(Modifier.weight(1f))
                ConversionBottomDock(
                    compatMode = state.compatMode,
                    autoSave = state.autoSaveToGallery,
                    targetFormat = state.targetFormat,
                    targetItems = dockTargetItems,
                    convertibleCount = dockConvertibleCount,
                    isProcessing = state.isProcessing,
                    done = state.convertDone,
                    total = state.convertTotal,
                    shareOutputs = state.recentGalleryOutputs,
                    showIdleHint = false,
                    compact = true,
                    onToggleCompatMode = onToggleCompatMode,
                    onToggleAutoSave = onToggleAutoSave,
                    onTargetFormatChanged = onTargetFormatChanged,
                    onConvert = onDockConvert,
                    onCancel = onCancelConversion,
                    onShare = onShare,
                )
            }
            Column(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxHeight(),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                GalleryScanningBar(state = state)
                GalleryGridArea(
                    state = state,
                    isCompactHeight = true,
                    bottomReserveDp = 12,
                    onRefreshGallery = onRefreshGallery,
                    onToggleSelect = onToggleSelect,
                    onSelectSingle = onSelectSingle,
                    onRangeSelect = onRangeSelect,
                    onInspect = onInspect,
                    onAddMorePhotos = onRequestPermission,
                    modifier = Modifier.weight(1f).fillMaxWidth()
                )
            }
        } else {
            val showFloatingDock = state.isGallerySelectionMode ||
                focusedConvertibleItem != null ||
                state.isProcessing ||
                state.recentGalleryOutputs.isNotEmpty()
            Column(
                modifier = Modifier
                    .weight(1.2f)
                    .fillMaxHeight(),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                if (state.isPartialGalleryPermission) {
                    PartialAccessBanner(
                        onAddPhotos = onRequestPermission,
                        compact = false
                    )
                }
                GalleryFilterChipsRow(
                    state = state,
                    onFilterChanged = onFilterChanged,
                    spacing = 8.dp,
                    modifier = Modifier.fillMaxWidth()
                )
                if (visibleConvertible.isNotEmpty()) {
                    val visibleSelectedCount = visibleConvertible.count { it.selected }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            text = when {
                                !state.isGallerySelectionMode ->
                                    stringResource(R.string.gallery_selection_summary_zero, visibleConvertible.size)
                                visibleSelectedCount == 0 ->
                                    stringResource(R.string.gallery_selection_summary_selecting_zero, visibleConvertible.size)
                                else ->
                                    stringResource(
                                        R.string.gallery_selection_summary_count,
                                        visibleSelectedCount,
                                        visibleConvertible.size
                                    )
                            },
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f).padding(end = 8.dp)
                        )
                        if (state.isGallerySelectionMode) {
                            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                TextButton(
                                    onClick = onToggleSelectAll,
                                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp),
                                    modifier = Modifier.height(30.dp)
                                ) {
                                    Text(
                                        stringResource(if (allVisibleSelected) R.string.deselect_all else R.string.select_all),
                                        style = MaterialTheme.typography.labelMedium,
                                        maxLines = 1
                                    )
                                }
                                FilledTonalButton(
                                    onClick = { onSetSelectionMode(false) },
                                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 2.dp),
                                    modifier = Modifier.height(30.dp)
                                ) {
                                    Text(
                                        stringResource(R.string.done_action),
                                        style = MaterialTheme.typography.labelMedium,
                                        maxLines = 1
                                    )
                                }
                            }
                        } else {
                            FilledTonalButton(
                                onClick = { onSetSelectionMode(true) },
                                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 2.dp),
                                modifier = Modifier.height(30.dp)
                            ) {
                                Icon(Icons.Rounded.DoneAll, contentDescription = null, modifier = Modifier.size(15.dp))
                                Spacer(Modifier.width(4.dp))
                                Text(
                                    stringResource(R.string.select_mode),
                                    style = MaterialTheme.typography.labelMedium,
                                    maxLines = 1
                                )
                            }
                        }
                    }
                }
                StatusBannerStrip(
                    statusBanner = state.statusBanner,
                    isError = state.statusBannerIsError,
                    showRetryFailed = state.lastFailedIds.isNotEmpty() && !state.isProcessing,
                    onRetryFailed = onRetryFailed,
                    showDeleteOriginals = state.lastConvertedOriginalUris.isNotEmpty() && !state.isProcessing,
                    onDeleteOriginals = onDeleteOriginals,
                    onDismiss = onDismissBanner
                )
                GalleryScanningBar(state = state)
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth()
                ) {
                    GalleryGridArea(
                        state = state,
                        isCompactHeight = false,
                        bottomReserveDp = if (showFloatingDock) 138 else 16,
                        onRefreshGallery = onRefreshGallery,
                        onToggleSelect = onToggleSelect,
                        onSelectSingle = onSelectSingle,
                        onRangeSelect = onRangeSelect,
                        onInspect = onInspect,
                        onAddMorePhotos = onRequestPermission,
                        modifier = Modifier.fillMaxSize()
                    )
                    if (showFloatingDock) {
                        ConversionBottomDock(
                            compatMode = state.compatMode,
                            autoSave = state.autoSaveToGallery,
                            targetFormat = state.targetFormat,
                            targetItems = dockTargetItems,
                            convertibleCount = dockConvertibleCount,
                            isProcessing = state.isProcessing,
                            done = state.convertDone,
                            total = state.convertTotal,
                            shareOutputs = state.recentGalleryOutputs,
                            showIdleHint = state.isGallerySelectionMode && selectedItems.isEmpty(),
                            compact = false,
                            floating = true,
                            onToggleCompatMode = onToggleCompatMode,
                            onToggleAutoSave = onToggleAutoSave,
                            onTargetFormatChanged = onTargetFormatChanged,
                            onConvert = onDockConvert,
                            onCancel = onCancelConversion,
                            onShare = onShare,
                            modifier = Modifier
                                .align(Alignment.BottomCenter)
                                .padding(bottom = 10.dp)
                        )
                    }
                }
            }
        }

        if (isExpanded) {
            Surface(
                modifier = Modifier
                    .weight(0.8f)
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
}

@Composable
private fun PartialAccessBanner(
    onAddPhotos: () -> Unit,
    compact: Boolean,
) {
    Surface(
        shape = MaterialTheme.shapes.medium,
        color = MaterialTheme.colorScheme.secondaryContainer.copy(alpha = 0.72f),
        modifier = Modifier.fillMaxWidth()
    ) {
        if (compact) {
            Column(
                modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                Text(
                    text = stringResource(R.string.partial_access_hint),
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSecondaryContainer
                )
                FilledTonalButton(
                    onClick = onAddPhotos,
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp),
                    modifier = Modifier.fillMaxWidth().height(34.dp)
                ) {
                    Icon(Icons.Rounded.Add, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(4.dp))
                    Text(stringResource(R.string.add_more_photos), maxLines = 1)
                }
            }
        } else {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Icon(
                    imageVector = Icons.Rounded.PhotoLibrary,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.onSecondaryContainer,
                    modifier = Modifier.size(18.dp)
                )
                Text(
                    text = stringResource(R.string.partial_access_hint),
                    style = MaterialTheme.typography.labelLarge,
                    color = MaterialTheme.colorScheme.onSecondaryContainer,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f)
                )
                FilledTonalButton(
                    onClick = onAddPhotos,
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp),
                    modifier = Modifier.height(34.dp)
                ) {
                    Icon(Icons.Rounded.Add, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(4.dp))
                    Text(stringResource(R.string.add_more_photos), maxLines = 1)
                }
            }
        }
    }
}

@Composable
private fun GalleryScanningBar(state: LivmoUiState) {
    if (state.isScanningGallery && !state.isRefreshingGallery && state.galleryItems.isNotEmpty()) {
        Surface(
            shape = MaterialTheme.shapes.medium,
            color = MaterialTheme.colorScheme.surfaceContainerLow,
            modifier = Modifier.fillMaxWidth()
        ) {
            Column(
                modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                Text(
                    text = state.scanProgressText ?: stringResource(R.string.gallery_scanning),
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun GalleryGridArea(
    state: LivmoUiState,
    isCompactHeight: Boolean,
    bottomReserveDp: Int,
    onRefreshGallery: () -> Unit,
    onToggleSelect: (MediaTaskItem) -> Unit,
    onSelectSingle: (MediaTaskItem) -> Unit,
    onRangeSelect: (List<String>, String, String, Boolean, Map<String, Boolean>) -> Unit,
    onInspect: (MediaTaskItem) -> Unit,
    onAddMorePhotos: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val viewConfig = LocalViewConfiguration.current
    val itemBounds = remember { mutableStateMapOf<String, Rect>() }
    LaunchedEffect(state.galleryFilter) {
        itemBounds.clear()
    }
    val currentItems by rememberUpdatedState(state.currentList)
    val isSelectionMode by rememberUpdatedState(state.isGallerySelectionMode)

    PullToRefreshBox(
        isRefreshing = state.isRefreshingGallery,
        onRefresh = onRefreshGallery,
        modifier = modifier
    ) {
        if (state.isScanningGallery && state.galleryItems.isEmpty()) {
            Surface(
                shape = MaterialTheme.shapes.large,
                color = MaterialTheme.colorScheme.surfaceContainerLow,
                modifier = Modifier.fillMaxSize()
            ) {
                Column(
                    modifier = Modifier.fillMaxSize().padding(24.dp),
                    verticalArrangement = Arrangement.Center,
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    CircularProgressIndicator()
                    Spacer(Modifier.height(14.dp))
                    Text(
                        text = state.scanProgressText ?: stringResource(R.string.gallery_scanning),
                        style = MaterialTheme.typography.bodyMedium
                    )
                }
            }
        } else if (state.currentList.isEmpty()) {
            Surface(
                shape = MaterialTheme.shapes.large,
                color = MaterialTheme.colorScheme.surfaceContainerLow,
                modifier = Modifier.fillMaxSize()
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .verticalScroll(rememberScrollState())
                        .padding(24.dp),
                    verticalArrangement = Arrangement.Center,
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    Text(
                        text = stringResource(R.string.gallery_empty_result),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Spacer(Modifier.height(10.dp))
                    Text(
                        text = stringResource(R.string.playback_tip_android),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.85f)
                    )
                    if (state.isPartialGalleryPermission) {
                        Spacer(Modifier.height(12.dp))
                        FilledTonalButton(onClick = onAddMorePhotos) {
                            Icon(Icons.Rounded.Add, contentDescription = null, modifier = Modifier.size(18.dp))
                            Spacer(Modifier.width(6.dp))
                            Text(stringResource(R.string.add_more_photos))
                        }
                    }
                }
            }
        } else {
            LazyVerticalGrid(
                columns = GridCells.Adaptive(minSize = if (isCompactHeight) 128.dp else 148.dp),
                modifier = Modifier
                    .fillMaxSize()
                    .pointerInput(state.isGallerySelectionMode) {
                        if (!isSelectionMode) return@pointerInput
                        awaitEachGesture {
                            val down = awaitFirstDown(requireUnconsumed = false)
                            val startPos = down.position
                            var swipeSelectActive = false
                            var swipeDecided = false
                            var anchorId: String? = null
                            var dragTargetSelected = true
                            var baseline: Map<String, Boolean> = emptyMap()
                            var visibleIds: List<String> = emptyList()

                            while (true) {
                                val event = awaitPointerEvent()
                                val change = event.changes.firstOrNull { it.id == down.id } ?: event.changes.firstOrNull()
                                if (change == null || !change.pressed) break

                                val dx = change.position.x - startPos.x
                                val dy = change.position.y - startPos.y

                                if (!swipeDecided && hypot(dx, dy) > viewConfig.touchSlop) {
                                    if (abs(dx) > abs(dy) * 1.15f) {
                                        swipeDecided = true
                                        swipeSelectActive = true
                                        val startHitId = itemBounds.entries
                                            .firstOrNull { it.value.contains(startPos) }?.key
                                            ?: itemBounds.entries.firstOrNull { it.value.contains(change.position) }?.key
                                        if (startHitId != null) {
                                            anchorId = startHitId
                                            visibleIds = currentItems.map { it.id }
                                            baseline = currentItems.associate { it.id to it.selected }
                                            dragTargetSelected = !(baseline[startHitId] ?: false)
                                            onRangeSelect(visibleIds, startHitId, startHitId, dragTargetSelected, baseline)
                                        }
                                    } else {
                                        break
                                    }
                                }

                                if (swipeSelectActive) {
                                    change.consume()
                                    val anchor = anchorId ?: continue
                                    val hitId = itemBounds.entries.firstOrNull { it.value.contains(change.position) }?.key
                                    if (hitId != null) {
                                        onRangeSelect(visibleIds, anchor, hitId, dragTargetSelected, baseline)
                                    }
                                }
                            }
                        }
                    },
                verticalArrangement = Arrangement.spacedBy(if (isCompactHeight) 8.dp else 10.dp),
                horizontalArrangement = Arrangement.spacedBy(if (isCompactHeight) 8.dp else 10.dp),
                contentPadding = PaddingValues(bottom = bottomReserveDp.dp)
            ) {
                items(state.currentList, key = { it.id }) { item ->
                    DisposableEffect(item.id) {
                        onDispose {
                            itemBounds.remove(item.id)
                        }
                    }
                    Box(
                        modifier = Modifier.onGloballyPositioned { coords ->
                            itemBounds[item.id] = coords.boundsInParent()
                        }
                    ) {
                        GalleryPhotoCard(
                            item = item,
                            isSelectionMode = state.isGallerySelectionMode,
                            isFocused = !state.isGallerySelectionMode && state.selectedItemId == item.id,
                            onClick = {
                                if (state.isGallerySelectionMode) {
                                    onToggleSelect(item)
                                } else {
                                    onSelectSingle(item)
                                }
                            },
                            onInfoClick = { onInspect(item) }
                        )
                    }
                }
                item(span = { GridItemSpan(maxLineSpan) }) {
                    Surface(
                        shape = MaterialTheme.shapes.medium,
                        color = MaterialTheme.colorScheme.surfaceContainerLow,
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(top = 4.dp)
                    ) {
                        Text(
                            text = stringResource(R.string.playback_tip_android),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp)
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun GalleryFilterChipsColumn(
    state: LivmoUiState,
    onFilterChanged: (GalleryFilter) -> Unit,
) {
    val chips = listOf(
        Triple(GalleryFilter.All, R.string.filter_all, state.galleryItems.size),
        Triple(GalleryFilter.LiveOnly, R.string.filter_live, state.galleryItems.count { it.isLivePhoto }),
        Triple(GalleryFilter.GoogleMotion, R.string.filter_google_motion, state.galleryItems.count { it.isGoogleMotion }),
        Triple(GalleryFilter.HuaweiLive, R.string.filter_huawei, state.galleryItems.count { it.isHuaweiLive }),
        Triple(GalleryFilter.VivoLive, R.string.filter_vivo, state.galleryItems.count { it.isVivoLive }),
    )
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        chips.forEach { (filter, labelRes, count) ->
            FilterChip(
                selected = state.galleryFilter == filter,
                onClick = { onFilterChanged(filter) },
                label = { Text("${stringResource(labelRes)} ($count)", maxLines = 1) },
                modifier = Modifier.fillMaxWidth()
            )
        }
    }
}

@Composable
private fun ConvertActionButton(
    count: Int,
    isProcessing: Boolean,
    done: Int,
    total: Int,
    onClick: () -> Unit,
    onCancel: () -> Unit,
    compact: Boolean,
    modifier: Modifier = Modifier,
) {
    if (isProcessing) {
        Column(
            modifier = modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            if (total > 0) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = "${stringResource(R.string.convert_now)} ($done / $total)",
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
                LinearProgressIndicator(
                    progress = { (done.toFloat() / total.coerceAtLeast(1)).coerceIn(0f, 1f) },
                    modifier = Modifier.fillMaxWidth()
                )
            } else {
                LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
            }
            OutlinedButton(
                onClick = onCancel,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(if (compact) 38.dp else 44.dp)
            ) {
                Text(stringResource(R.string.cancel), maxLines = 1)
            }
        }
    } else {
        Button(
            onClick = onClick,
            enabled = count > 0,
            modifier = modifier
                .fillMaxWidth()
                .height(if (compact) 40.dp else 48.dp)
        ) {
            Icon(Icons.Rounded.PlayArrow, contentDescription = null, modifier = Modifier.size(20.dp))
            Spacer(Modifier.width(6.dp))
            Text("${stringResource(R.string.convert_now)} ($count)", maxLines = 1)
        }
    }
}

@Composable
private fun GalleryFilterChipsRow(
    state: LivmoUiState,
    onFilterChanged: (GalleryFilter) -> Unit,
    spacing: androidx.compose.ui.unit.Dp,
    modifier: Modifier = Modifier,
) {
    val chips = listOf(
        Triple(GalleryFilter.All, R.string.filter_all, state.galleryItems.size),
        Triple(GalleryFilter.LiveOnly, R.string.filter_live, state.galleryItems.count { it.isLivePhoto }),
        Triple(GalleryFilter.GoogleMotion, R.string.filter_google_motion, state.galleryItems.count { it.isGoogleMotion }),
        Triple(GalleryFilter.HuaweiLive, R.string.filter_huawei, state.galleryItems.count { it.isHuaweiLive }),
        Triple(GalleryFilter.VivoLive, R.string.filter_vivo, state.galleryItems.count { it.isVivoLive }),
    )
    Row(
        modifier = modifier.horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(spacing),
        verticalAlignment = Alignment.CenterVertically
    ) {
        chips.forEach { (filter, labelRes, count) ->
            FilterChip(
                selected = state.galleryFilter == filter,
                onClick = { onFilterChanged(filter) },
                label = { Text("${stringResource(labelRes)} ($count)", maxLines = 1) }
            )
        }
    }
}

private object GalleryThumbnailCache {
    private val cache = object : LruCache<String, Bitmap>(24 * 1024 * 1024) {
        override fun sizeOf(key: String, value: Bitmap): Int = value.byteCount.coerceAtLeast(1)
    }

    fun get(key: String): Bitmap? = cache.get(key)

    fun put(key: String, bitmap: Bitmap) {
        cache.put(key, bitmap)
    }
}

@Composable
internal fun rememberTaskThumbnail(item: MediaTaskItem, sizePx: Int = 320): Bitmap? {
    val context = LocalContext.current
    val key = remember(item.id, item.contentUri, item.inputPath, sizePx) {
        val base = item.contentUri?.toString() ?: item.inputPath
        if (base.isNotEmpty()) "$base@$sizePx" else ""
    }
    val initialThumb = remember(key) {
        if (key.isNotEmpty()) GalleryThumbnailCache.get(key) else null
    }
    val thumbnail by produceState<Bitmap?>(initialValue = initialThumb, key) {
        if (value == null && key.isNotEmpty()) {
            value = withContext(Dispatchers.IO) {
                GalleryThumbnailCache.get(key) ?: loadThumbnailBitmap(context, item, sizePx)?.also { bmp ->
                    GalleryThumbnailCache.put(key, bmp)
                }
            }
        }
    }
    return thumbnail
}

private fun loadThumbnailBitmap(context: Context, item: MediaTaskItem, sizePx: Int): Bitmap? {
    item.contentUri?.let { uri ->
        runCatching {
            return context.contentResolver.loadThumbnail(uri, Size(sizePx, sizePx), null)
        }
    }
    if (item.inputPath.isNotEmpty()) {
        val file = File(item.inputPath)
        if (file.canRead()) {
            runCatching {
                val src = ImageDecoder.createSource(file)
                return ImageDecoder.decodeBitmap(src) { decoder, info, _ ->
                    val maxDim = maxOf(info.size.width, info.size.height)
                    if (maxDim > sizePx && sizePx > 0) {
                        decoder.setTargetSampleSize((maxDim / sizePx).coerceAtLeast(1))
                    }
                }
            }
        }
    }
    return null
}

@Composable
private fun GalleryPhotoCard(
    item: MediaTaskItem,
    isSelectionMode: Boolean,
    isFocused: Boolean = false,
    onClick: () -> Unit,
    onInfoClick: () -> Unit,
) {
    val thumbnail = rememberTaskThumbnail(item, sizePx = 320)

    Card(
        shape = MaterialTheme.shapes.medium,
        colors = CardDefaults.cardColors(
            containerColor = if (item.selected || isFocused) {
                MaterialTheme.colorScheme.primaryContainer
            } else {
                MaterialTheme.colorScheme.surfaceContainer
            }
        ),
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
    ) {
        Column {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .aspectRatio(1f)
                    .background(MaterialTheme.colorScheme.surfaceVariant)
            ) {
                if (thumbnail != null) {
                    Image(
                        bitmap = thumbnail!!.asImageBitmap(),
                        contentDescription = item.displayName,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier.fillMaxSize()
                    )
                } else {
                    Icon(
                        imageVector = if (item.isMotionPhoto) Icons.Rounded.Movie else Icons.Rounded.PhotoLibrary,
                        contentDescription = null,
                        modifier = Modifier.align(Alignment.Center).size(36.dp),
                        tint = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }

                // Type badge
                Surface(
                    shape = MaterialTheme.shapes.small,
                    color = MaterialTheme.colorScheme.surface.copy(alpha = 0.88f),
                    modifier = Modifier.align(Alignment.TopStart).padding(6.dp)
                ) {
                    Text(
                        text = when {
                            item.isHuaweiLive -> stringResource(R.string.kind_huawei_live)
                            item.isVivoLivePair -> stringResource(R.string.kind_vivo_legacy)
                            item.isVivoLive -> stringResource(R.string.kind_vivo_live)
                            item.isMotionPhoto -> stringResource(R.string.kind_motion)
                            else -> stringResource(R.string.kind_live)
                        },
                        style = MaterialTheme.typography.labelSmall,
                        modifier = Modifier.padding(horizontal = 6.dp, vertical = 3.dp)
                    )
                }

                // Selection indicator (top-right)
                if (item.selected || isFocused) {
                    Icon(
                        imageVector = Icons.Rounded.CheckCircle,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.primary,
                        modifier = Modifier
                            .align(Alignment.TopEnd)
                            .padding(6.dp)
                            .size(24.dp)
                            .background(Color.White, CircleShape)
                    )
                } else if (isSelectionMode) {
                    Box(
                        modifier = Modifier
                            .align(Alignment.TopEnd)
                            .padding(7.dp)
                            .size(22.dp)
                            .clip(CircleShape)
                            .background(Color.Black.copy(alpha = 0.28f))
                    )
                }

                // Subtle Converted / Converting badge (bottom-end) so converted items remain selectable
                if (item.status == TaskStatus.Done && !item.selected) {
                    Surface(
                        shape = CircleShape,
                        color = MaterialTheme.colorScheme.primary.copy(alpha = 0.9f),
                        modifier = Modifier.align(Alignment.BottomEnd).padding(6.dp)
                    ) {
                        Text(
                            text = stringResource(R.string.badge_done),
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onPrimary,
                            modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp)
                        )
                    }
                } else if (item.status == TaskStatus.Converting) {
                    CircularProgressIndicator(
                        strokeWidth = 2.dp,
                        modifier = Modifier
                            .align(Alignment.BottomEnd)
                            .padding(6.dp)
                            .size(20.dp)
                    )
                }
            }

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 8.dp, end = 4.dp, top = 4.dp, bottom = 4.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = item.message ?: item.displayName,
                    style = MaterialTheme.typography.labelMedium,
                    color = if (item.status == TaskStatus.Failed) {
                        MaterialTheme.colorScheme.error
                    } else {
                        MaterialTheme.colorScheme.onSurface
                    },
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f)
                )
                IconButton(onClick = onInfoClick, modifier = Modifier.size(30.dp)) {
                    Icon(
                        imageVector = if (item.status == TaskStatus.Failed) {
                            Icons.Rounded.ErrorOutline
                        } else {
                            Icons.Rounded.PlayCircle
                        },
                        contentDescription = stringResource(R.string.preview_play),
                        tint = if (item.status == TaskStatus.Failed) {
                            MaterialTheme.colorScheme.error
                        } else {
                            MaterialTheme.colorScheme.primary
                        },
                        modifier = Modifier.size(20.dp)
                    )
                }
            }
        }
    }
}

