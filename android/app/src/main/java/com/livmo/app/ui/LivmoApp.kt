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

    var pendingDeleteCount by remember { mutableStateOf(0) }
    val deleteOriginalsLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.StartIntentSenderForResult()
    ) { res ->
        if (res.resultCode == Activity.RESULT_OK && pendingDeleteCount > 0) {
            vm.onOriginalsDeleted(pendingDeleteCount)
        }
        pendingDeleteCount = 0
    }

    val requestDeleteOriginals: () -> Unit = {
        val uris = state.lastConvertedOriginalUris
        if (uris.isNotEmpty()) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                pendingDeleteCount = uris.size
                val pi = MediaStore.createDeleteRequest(context.contentResolver, uris)
                deleteOriginalsLauncher.launch(IntentSenderRequest.Builder(pi.intentSender).build())
            } else {
                var deleted = 0
                for (uri in uris) {
                    try {
                        if (context.contentResolver.delete(uri, null, null) > 0) {
                            deleted++
                        }
                    } catch (sec: SecurityException) {
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q && sec is RecoverableSecurityException) {
                            pendingDeleteCount = 1
                            deleteOriginalsLauncher.launch(
                                IntentSenderRequest.Builder(sec.userAction.actionIntent.intentSender).build()
                            )
                            break
                        }
                    }
                }
                if (deleted > 0) {
                    vm.onOriginalsDeleted(deleted)
                }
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
                            onDropUris = vm::importUris,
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

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun GalleryTabContent(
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

    val selectedItems = state.galleryItems.filter { it.selected && it.isConvertible }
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
private fun rememberTaskThumbnail(item: MediaTaskItem, sizePx: Int = 320): Bitmap? {
    val context = LocalContext.current
    val key = remember(item.id, item.contentUri, item.inputPath) {
        item.contentUri?.toString() ?: item.inputPath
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

@Composable
private fun ImportTabContent(
    state: LivmoUiState,
    isExpanded: Boolean,
    isCompactHeight: Boolean,
    onPickPhotos: () -> Unit,
    onPickFiles: () -> Unit,
    onDropUris: (List<Uri>) -> Unit,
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
                (context as? Activity)?.requestDragAndDropPermissions(dragEvent)
                val uris = buildList {
                    for (i in 0 until clipData.itemCount) {
                        clipData.getItemAt(i)?.uri?.let(::add)
                    }
                }
                if (uris.isEmpty()) return false
                onDropUris(uris)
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
private fun targetFormatLabel(fmt: TargetFormat): String = when (fmt) {
    TargetFormat.Auto -> stringResource(R.string.target_format_auto)
    TargetFormat.LivePhoto -> stringResource(R.string.target_format_live)
    TargetFormat.MotionPhoto -> stringResource(R.string.target_format_motion)
    TargetFormat.HuaweiLive -> stringResource(R.string.target_format_huawei)
    TargetFormat.VivoLive -> stringResource(R.string.target_format_vivo)
}

@Composable
private fun resolvedTargetLabel(targetFormat: TargetFormat, items: List<MediaTaskItem>): String {
    if (targetFormat != TargetFormat.Auto) return targetFormatLabel(targetFormat)
    if (items.isEmpty()) return stringResource(R.string.target_format_auto)
    val resolved = items.map { com.livmo.app.viewmodel.resolveTargetFormat(targetFormat, it) }.distinct()
    if (resolved.size == 1) return targetFormatLabel(resolved.first())
    return stringResource(R.string.target_format_auto)
}

@Composable
private fun ConversionBottomDock(
    compatMode: Boolean,
    autoSave: Boolean,
    targetFormat: TargetFormat,
    targetItems: List<MediaTaskItem>,
    convertibleCount: Int,
    isProcessing: Boolean,
    done: Int,
    total: Int,
    shareOutputs: List<String>,
    showIdleHint: Boolean,
    compact: Boolean,
    floating: Boolean = false,
    onToggleCompatMode: () -> Unit,
    onToggleAutoSave: () -> Unit,
    onTargetFormatChanged: (TargetFormat) -> Unit,
    onConvert: () -> Unit,
    onCancel: () -> Unit,
    onShare: (List<String>) -> Unit,
    modifier: Modifier = Modifier,
) {
    var menuExpanded by remember { mutableStateOf(false) }
    val resolvedLabel = resolvedTargetLabel(targetFormat, targetItems)

    Surface(
        shape = if (floating) MaterialTheme.shapes.extraLarge else MaterialTheme.shapes.large,
        color = if (floating) {
            MaterialTheme.colorScheme.surfaceContainerHighest.copy(alpha = 0.96f)
        } else {
            MaterialTheme.colorScheme.surfaceContainerHigh
        },
        tonalElevation = if (floating) 6.dp else 0.dp,
        shadowElevation = if (floating) 10.dp else 0.dp,
        modifier = modifier.fillMaxWidth()
    ) {
        Column(
            modifier = Modifier.padding(horizontal = 12.dp, vertical = if (compact) 8.dp else 10.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            // Output Configuration Row: explicit dropdown menu so it is unmistakably the Output Target
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                Box {
                    Surface(
                        shape = MaterialTheme.shapes.small,
                        color = MaterialTheme.colorScheme.primaryContainer,
                        modifier = Modifier
                            .clip(MaterialTheme.shapes.small)
                            .clickable { menuExpanded = true }
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp)
                        ) {
                            Text(
                                text = "${stringResource(R.string.output_label)}:",
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onPrimaryContainer.copy(alpha = 0.78f),
                                maxLines = 1
                            )
                            Text(
                                text = targetFormatLabel(targetFormat),
                                style = MaterialTheme.typography.labelMedium,
                                fontWeight = FontWeight.SemiBold,
                                color = MaterialTheme.colorScheme.onPrimaryContainer,
                                maxLines = 1
                            )
                            Icon(
                                imageVector = Icons.Rounded.ArrowDropDown,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.onPrimaryContainer,
                                modifier = Modifier.size(16.dp)
                            )
                        }
                    }
                    DropdownMenu(
                        expanded = menuExpanded,
                        onDismissRequest = { menuExpanded = false }
                    ) {
                        val options = listOf(
                            TargetFormat.Auto,
                            TargetFormat.LivePhoto,
                            TargetFormat.MotionPhoto,
                            TargetFormat.HuaweiLive,
                            TargetFormat.VivoLive,
                        )
                        options.forEach { fmt ->
                            val isSelected = targetFormat == fmt
                            DropdownMenuItem(
                                text = {
                                    Text(
                                        text = targetFormatLabel(fmt),
                                        fontWeight = if (isSelected) FontWeight.SemiBold else FontWeight.Normal
                                    )
                                },
                                trailingIcon = if (isSelected) {
                                    {
                                        Icon(
                                            imageVector = Icons.Rounded.Check,
                                            contentDescription = null,
                                            tint = MaterialTheme.colorScheme.primary
                                        )
                                    }
                                } else null,
                                onClick = {
                                    menuExpanded = false
                                    onTargetFormatChanged(fmt)
                                }
                            )
                        }
                    }
                }

                if (!compact) {
                    Spacer(Modifier.weight(1f))
                    Surface(
                        shape = MaterialTheme.shapes.small,
                        color = if (compatMode) MaterialTheme.colorScheme.secondaryContainer else MaterialTheme.colorScheme.surfaceContainerHighest,
                        modifier = Modifier
                            .clip(MaterialTheme.shapes.small)
                            .clickable(onClick = onToggleCompatMode)
                    ) {
                        Text(
                            text = stringResource(if (compatMode) R.string.active_mode_compat else R.string.active_mode_lossless),
                            style = MaterialTheme.typography.labelSmall,
                            color = if (compatMode) MaterialTheme.colorScheme.onSecondaryContainer else MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            modifier = Modifier.padding(horizontal = 8.dp, vertical = 5.dp)
                        )
                    }
                    Surface(
                        shape = MaterialTheme.shapes.small,
                        color = if (autoSave) MaterialTheme.colorScheme.secondaryContainer else MaterialTheme.colorScheme.surfaceContainerHighest,
                        modifier = Modifier
                            .clip(MaterialTheme.shapes.small)
                            .clickable(onClick = onToggleAutoSave)
                    ) {
                        Text(
                            text = stringResource(if (autoSave) R.string.active_save_on else R.string.active_save_off),
                            style = MaterialTheme.typography.labelSmall,
                            color = if (autoSave) MaterialTheme.colorScheme.onSecondaryContainer else MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            modifier = Modifier.padding(horizontal = 8.dp, vertical = 5.dp)
                        )
                    }
                }
            }

            if (compact) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Surface(
                        shape = MaterialTheme.shapes.small,
                        color = if (compatMode) MaterialTheme.colorScheme.secondaryContainer else MaterialTheme.colorScheme.surfaceContainerHighest,
                        modifier = Modifier
                            .clip(MaterialTheme.shapes.small)
                            .clickable(onClick = onToggleCompatMode)
                    ) {
                        Text(
                            text = stringResource(if (compatMode) R.string.active_mode_compat else R.string.active_mode_lossless),
                            style = MaterialTheme.typography.labelSmall,
                            color = if (compatMode) MaterialTheme.colorScheme.onSecondaryContainer else MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp)
                        )
                    }
                    Surface(
                        shape = MaterialTheme.shapes.small,
                        color = if (autoSave) MaterialTheme.colorScheme.secondaryContainer else MaterialTheme.colorScheme.surfaceContainerHighest,
                        modifier = Modifier
                            .clip(MaterialTheme.shapes.small)
                            .clickable(onClick = onToggleAutoSave)
                    ) {
                        Text(
                            text = stringResource(if (autoSave) R.string.active_save_on else R.string.active_save_off),
                            style = MaterialTheme.typography.labelSmall,
                            color = if (autoSave) MaterialTheme.colorScheme.onSecondaryContainer else MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp)
                        )
                    }
                }
            }

            if (isProcessing) {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    if (total > 0) {
                        Text(
                            text = "${stringResource(R.string.convert_now)} ($done / $total)",
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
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
                            .height(if (compact) 36.dp else 40.dp)
                    ) {
                        Text(stringResource(R.string.cancel), maxLines = 1)
                    }
                }
            } else if (convertibleCount > 0 || shareOutputs.isNotEmpty()) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    if (convertibleCount > 0) {
                        val allMatchTarget = targetItems.isNotEmpty() && targetItems.all { it.alreadyMatchesTarget(targetFormat) }
                        val isZh = LocalConfiguration.current.locales[0]?.language?.startsWith("zh") == true
                        Button(
                            onClick = onConvert,
                            enabled = !allMatchTarget,
                            modifier = Modifier
                                .weight(1f)
                                .height(if (compact) 40.dp else 46.dp)
                        ) {
                            Icon(
                                imageVector = if (allMatchTarget) Icons.Rounded.Check else Icons.Rounded.PlayArrow,
                                contentDescription = null,
                                modifier = Modifier.size(18.dp)
                            )
                            Spacer(Modifier.width(4.dp))
                            Text(
                                text = if (allMatchTarget) {
                                    if (isZh) "已是目标格式（无需转换）" else "Already $resolvedLabel"
                                } else {
                                    stringResource(R.string.convert_to_format, resolvedLabel, convertibleCount)
                                },
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    }
                    if (shareOutputs.isNotEmpty()) {
                        OutlinedButton(
                            onClick = { onShare(shareOutputs) },
                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                            modifier = if (convertibleCount == 0) {
                                Modifier.fillMaxWidth().height(if (compact) 38.dp else 44.dp)
                            } else {
                                Modifier.height(if (compact) 40.dp else 46.dp)
                            }
                        ) {
                            Icon(Icons.Rounded.Share, contentDescription = null, modifier = Modifier.size(16.dp))
                            Spacer(Modifier.width(4.dp))
                            Text("${stringResource(R.string.share_all_outputs)} (${shareOutputs.size})", maxLines = 1)
                        }
                    }
                }
            } else if (showIdleHint) {
                Text(
                    text = stringResource(R.string.select_hint_for_convert),
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.align(Alignment.CenterHorizontally)
                )
            }
        }
    }
}

@Composable
private fun StatusBannerStrip(
    statusBanner: String?,
    isError: Boolean = false,
    showRetryFailed: Boolean = false,
    onRetryFailed: () -> Unit = {},
    showDeleteOriginals: Boolean = false,
    onDeleteOriginals: () -> Unit = {},
    onDismiss: () -> Unit = {},
) {
    AnimatedVisibility(visible = statusBanner != null) {
        val bg = if (isError) MaterialTheme.colorScheme.errorContainer else MaterialTheme.colorScheme.tertiaryContainer
        val fg = if (isError) MaterialTheme.colorScheme.onErrorContainer else MaterialTheme.colorScheme.onTertiaryContainer
        Surface(
            shape = MaterialTheme.shapes.small,
            color = bg,
            modifier = Modifier.fillMaxWidth()
        ) {
            Row(
                modifier = Modifier.padding(start = 12.dp, end = 4.dp, top = 6.dp, bottom = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Icon(
                    imageVector = if (isError) Icons.Rounded.ErrorOutline else Icons.Rounded.CheckCircle,
                    contentDescription = null,
                    tint = fg,
                    modifier = Modifier.size(18.dp)
                )
                Text(
                    text = statusBanner.orEmpty(),
                    style = MaterialTheme.typography.labelLarge,
                    color = fg,
                    modifier = Modifier.weight(1f)
                )
                if (showRetryFailed) {
                    TextButton(
                        onClick = onRetryFailed,
                        contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp),
                        modifier = Modifier.height(30.dp)
                    ) {
                        Text(
                            text = stringResource(R.string.retry_failed),
                            style = MaterialTheme.typography.labelMedium,
                            color = fg,
                            maxLines = 1
                        )
                    }
                }
                if (showDeleteOriginals) {
                    TextButton(
                        onClick = onDeleteOriginals,
                        contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp),
                        modifier = Modifier.height(30.dp)
                    ) {
                        Text(
                            text = stringResource(R.string.delete_originals),
                            style = MaterialTheme.typography.labelMedium,
                            color = fg,
                            maxLines = 1
                        )
                    }
                }
                IconButton(onClick = onDismiss, modifier = Modifier.size(28.dp)) {
                    Icon(
                        imageVector = Icons.Rounded.Close,
                        contentDescription = "Dismiss",
                        tint = fg,
                        modifier = Modifier.size(16.dp)
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SettingsScreen(
    state: LivmoUiState,
    onBack: () -> Unit,
    onCompatChanged: (Boolean) -> Unit,
    onAutoSaveChanged: (Boolean) -> Unit,
    onTargetFormatChanged: (TargetFormat) -> Unit,
    onThemeModeChanged: (ThemeMode) -> Unit,
    onDynamicColorChanged: (Boolean) -> Unit,
    onLanguageChanged: (AppLanguage) -> Unit,
    onRebuildGalleryIndex: () -> Unit,
    onClearCache: () -> Unit,
    onOpenLicenses: () -> Unit,
) {
    Scaffold(
        topBar = {
            TopAppBar(
                colors = TopAppBarDefaults.topAppBarColors(
                    containerColor = MaterialTheme.colorScheme.background
                ),
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(
                            imageVector = Icons.AutoMirrored.Rounded.ArrowBack,
                            contentDescription = stringResource(R.string.back)
                        )
                    }
                },
                title = { Text(stringResource(R.string.settings_title)) }
            )
        }
    ) { innerPadding ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding),
            contentAlignment = Alignment.TopCenter
        ) {
            Column(
                modifier = Modifier
                    .widthIn(max = 720.dp)
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 16.dp, vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp)
            ) {
                AnimatedVisibility(visible = state.settingsMessage != null) {
                    Surface(
                        shape = MaterialTheme.shapes.medium,
                        color = MaterialTheme.colorScheme.primaryContainer,
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Text(
                            text = state.settingsMessage.orEmpty(),
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onPrimaryContainer,
                            modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp)
                        )
                    }
                }

                // Conversion settings
                SettingsSectionHeader(stringResource(R.string.settings_section_conversion))
                Card(
                    shape = MaterialTheme.shapes.large,
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh)
                ) {
                    Column(modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
                        SettingsSwitchItem(
                            title = stringResource(R.string.compat_mode),
                            subtitle = stringResource(R.string.compat_subtitle),
                            checked = state.compatMode,
                            onCheckedChange = onCompatChanged,
                        )
                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f))
                        SettingsSwitchItem(
                            title = stringResource(R.string.auto_save_gallery),
                            subtitle = stringResource(R.string.auto_save_subtitle),
                            checked = state.autoSaveToGallery,
                            onCheckedChange = onAutoSaveChanged,
                        )
                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f))
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(vertical = 10.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Text(
                                text = stringResource(R.string.target_format_title),
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.Medium
                            )
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(8.dp)
                            ) {
                                val options = listOf(
                                    TargetFormat.Auto to R.string.target_format_auto,
                                    TargetFormat.LivePhoto to R.string.target_format_live,
                                    TargetFormat.MotionPhoto to R.string.target_format_motion,
                                    TargetFormat.HuaweiLive to R.string.target_format_huawei,
                                    TargetFormat.VivoLive to R.string.target_format_vivo,
                                )
                                options.forEach { (fmt, labelRes) ->
                                    FilterChip(
                                        selected = state.targetFormat == fmt,
                                        onClick = { onTargetFormatChanged(fmt) },
                                        label = { Text(stringResource(labelRes)) }
                                    )
                                }
                            }
                        }
                    }
                }

                // Appearance settings
                SettingsSectionHeader(stringResource(R.string.settings_section_appearance))
                Card(
                    shape = MaterialTheme.shapes.large,
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh)
                ) {
                    Column(
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        SettingsDropdownRow(
                            title = stringResource(R.string.settings_theme),
                            selected = state.themeMode,
                            options = listOf(
                                ThemeMode.System to stringResource(R.string.theme_system),
                                ThemeMode.Light to stringResource(R.string.theme_light),
                                ThemeMode.Dark to stringResource(R.string.theme_dark),
                            ),
                            onSelected = onThemeModeChanged
                        )
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f))
                            SettingsSwitchItem(
                                title = stringResource(R.string.settings_dynamic_color),
                                subtitle = stringResource(R.string.settings_dynamic_color_desc),
                                checked = state.dynamicColor,
                                onCheckedChange = onDynamicColorChanged,
                            )
                        }
                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f))
                        SettingsDropdownRow(
                            title = stringResource(R.string.settings_language),
                            selected = state.appLanguage,
                            options = listOf(
                                AppLanguage.System to stringResource(R.string.lang_system),
                                AppLanguage.Zh to stringResource(R.string.lang_zh),
                                AppLanguage.En to stringResource(R.string.lang_en),
                            ),
                            onSelected = onLanguageChanged
                        )
                    }
                }

                // Storage & Gallery index
                SettingsSectionHeader(stringResource(R.string.settings_section_storage))
                Card(
                    shape = MaterialTheme.shapes.large,
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh)
                ) {
                    Column {
                        if (state.hasGalleryPermission) {
                            SettingsActionItem(
                                title = stringResource(R.string.settings_rebuild_index),
                                subtitle = stringResource(R.string.settings_rebuild_index_desc),
                                trailing = {
                                    Icon(
                                        imageVector = Icons.Rounded.Refresh,
                                        contentDescription = null,
                                        tint = MaterialTheme.colorScheme.primary
                                    )
                                },
                                onClick = onRebuildGalleryIndex,
                            )
                            HorizontalDivider(
                                modifier = Modifier.padding(horizontal = 16.dp),
                                color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f)
                            )
                        }
                        SettingsActionItem(
                            title = stringResource(R.string.settings_clear_cache),
                            subtitle = stringResource(
                                R.string.settings_clear_cache_desc,
                                formatSize(state.cacheSizeBytes.coerceAtLeast(0L).toULong())
                            ),
                            trailing = {
                                Icon(
                                    imageVector = Icons.Rounded.DeleteOutline,
                                    contentDescription = null,
                                    tint = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            },
                            onClick = onClearCache,
                        )
                    }
                }

                // About & FOSS Licenses
                SettingsSectionHeader(stringResource(R.string.settings_section_about))
                Card(
                    shape = MaterialTheme.shapes.large,
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh)
                ) {
                    Column {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp, vertical = 14.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp)
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(44.dp)
                                    .clip(MaterialTheme.shapes.medium)
                                    .background(MaterialTheme.colorScheme.primaryContainer),
                                contentAlignment = Alignment.Center
                            ) {
                                Icon(
                                    painter = painterResource(R.drawable.ic_livmo_mark),
                                    contentDescription = null,
                                    tint = MaterialTheme.colorScheme.onPrimaryContainer,
                                    modifier = Modifier.size(26.dp)
                                )
                            }
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = stringResource(R.string.app_name),
                                    style = MaterialTheme.typography.titleMedium,
                                    fontWeight = FontWeight.Bold
                                )
                                val rustCoreVer = remember { runCatching { coreVersion() }.getOrDefault("0.1.0") }
                                Text(
                                    text = stringResource(
                                        R.string.settings_version_format,
                                        BuildConfig.VERSION_NAME,
                                        rustCoreVer
                                    ),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                                Text(
                                    text = stringResource(R.string.settings_license_mit),
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.primary
                                )
                            }
                        }
                        HorizontalDivider(
                            modifier = Modifier.padding(horizontal = 16.dp),
                            color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f)
                        )
                        SettingsActionItem(
                            title = stringResource(R.string.settings_open_source_licenses),
                            subtitle = stringResource(R.string.settings_open_source_licenses_desc),
                            trailing = {
                                Icon(
                                    imageVector = Icons.AutoMirrored.Rounded.KeyboardArrowRight,
                                    contentDescription = null,
                                    tint = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            },
                            onClick = onOpenLicenses,
                        )
                    }
                }
                Spacer(Modifier.height(16.dp))
            }
        }
    }
}

@Composable
private fun <T> SettingsDropdownRow(
    title: String,
    selected: T,
    options: List<Pair<T, String>>,
    onSelected: (T) -> Unit,
) {
    var expanded by remember { mutableStateOf(false) }
    val selectedLabel = options.firstOrNull { it.first == selected }?.second.orEmpty()

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(MaterialTheme.shapes.medium)
            .clickable { expanded = true }
            .padding(vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleSmall
        )
        Box {
            Surface(
                shape = MaterialTheme.shapes.medium,
                color = MaterialTheme.colorScheme.surfaceContainerHighest
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    Text(
                        text = selectedLabel,
                        style = MaterialTheme.typography.labelLarge,
                        color = MaterialTheme.colorScheme.onSurface
                    )
                    Icon(
                        imageVector = Icons.Rounded.ArrowDropDown,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.size(20.dp)
                    )
                }
            }
            DropdownMenu(
                expanded = expanded,
                onDismissRequest = { expanded = false }
            ) {
                options.forEach { (value, label) ->
                    val isSelected = value == selected
                    DropdownMenuItem(
                        text = {
                            Text(
                                text = label,
                                fontWeight = if (isSelected) FontWeight.SemiBold else FontWeight.Normal
                            )
                        },
                        trailingIcon = if (isSelected) {
                            {
                                Icon(
                                    imageVector = Icons.Rounded.Check,
                                    contentDescription = null,
                                    tint = MaterialTheme.colorScheme.primary
                                )
                            }
                        } else {
                            null
                        },
                        onClick = {
                            expanded = false
                            onSelected(value)
                        }
                    )
                }
            }
        }
    }
}

@Composable
private fun SettingsSectionHeader(title: String) {
    Text(
        text = title,
        style = MaterialTheme.typography.labelLarge,
        color = MaterialTheme.colorScheme.primary,
        modifier = Modifier.padding(horizontal = 4.dp)
    )
}

@Composable
private fun SettingsSwitchItem(
    title: String,
    subtitle: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 8.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(modifier = Modifier.weight(1f).padding(end = 12.dp)) {
            Text(text = title, style = MaterialTheme.typography.titleSmall)
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

@Composable
private fun SettingsActionItem(
    title: String,
    subtitle: String,
    trailing: @Composable () -> Unit,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 14.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(modifier = Modifier.weight(1f).padding(end = 12.dp)) {
            Text(text = title, style = MaterialTheme.typography.titleSmall)
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }
        trailing()
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun OpenSourceLicensesScreen(onBack: () -> Unit) {
    Scaffold(
        topBar = {
            TopAppBar(
                colors = TopAppBarDefaults.topAppBarColors(
                    containerColor = MaterialTheme.colorScheme.background
                ),
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(
                            imageVector = Icons.AutoMirrored.Rounded.ArrowBack,
                            contentDescription = stringResource(R.string.back)
                        )
                    }
                },
                title = { Text(stringResource(R.string.settings_open_source_licenses)) }
            )
        }
    ) { innerPadding ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding),
            contentAlignment = Alignment.TopCenter
        ) {
            LazyColumn(
                modifier = Modifier
                    .widthIn(max = 720.dp)
                    .fillMaxSize(),
                contentPadding = PaddingValues(horizontal = 16.dp, vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                items(OpenSourceLicenses.all, key = { it.name }) { lib ->
                    LicenseCard(lib = lib)
                }
            }
        }
    }
}

@Composable
private fun LicenseCard(lib: OpenSourceLibrary) {
    var expanded by remember { mutableStateOf(false) }

    Card(
        shape = MaterialTheme.shapes.large,
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
        modifier = Modifier
            .fillMaxWidth()
            .clickable { expanded = !expanded }
    ) {
        Column(
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = lib.name,
                        style = MaterialTheme.typography.titleSmall,
                        fontWeight = FontWeight.SemiBold
                    )
                    Text(
                        text = "${lib.author} · ${lib.license}",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.primary
                    )
                }
                Icon(
                    imageVector = if (expanded) Icons.Rounded.ExpandLess else Icons.Rounded.ExpandMore,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }

            AnimatedVisibility(visible = expanded) {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f))
                    Text(
                        text = lib.url,
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Text(
                        text = lib.notice,
                        style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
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

@Composable
private fun InspectorDetailPane(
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
    val playerHolder = remember(uri) { arrayOfNulls<MediaPlayer>(1) }
    val videoSize = remember(uri) { intArrayOf(0, 0) }
    var textureViewRef by remember(uri) { mutableStateOf<TextureView?>(null) }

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

    DisposableEffect(uri) {
        onDispose {
            playerHolder[0]?.let { mp ->
                runCatching {
                    mp.stop()
                    mp.release()
                }
            }
            playerHolder[0] = null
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
                        val surface = Surface(st)
                        val mp = MediaPlayer().apply {
                            setDataSource(context, uri)
                            setSurface(surface)
                            isLooping = true
                            setOnVideoSizeChangedListener { _, width, height ->
                                videoSize[0] = width
                                videoSize[1] = height
                                applyCenterCrop(tv)
                            }
                            setOnInfoListener { _, what, _ ->
                                if (what == MediaPlayer.MEDIA_INFO_VIDEO_RENDERING_START) {
                                    onFirstFrameRendered()
                                }
                                false
                            }
                            setOnPreparedListener { prepared ->
                                videoSize[0] = prepared.videoWidth
                                videoSize[1] = prepared.videoHeight
                                applyCenterCrop(tv)
                                prepared.start()
                                onFirstFrameRendered()
                            }
                            prepareAsync()
                        }
                        playerHolder[0] = mp
                    }

                    override fun onSurfaceTextureSizeChanged(st: SurfaceTexture, w: Int, h: Int) {
                        applyCenterCrop(tv)
                    }

                    override fun onSurfaceTextureDestroyed(st: SurfaceTexture): Boolean {
                        playerHolder[0]?.let { mp ->
                            runCatching {
                                mp.stop()
                                mp.release()
                            }
                        }
                        playerHolder[0] = null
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

private fun detectItemHdrGainMap(context: Context, item: MediaTaskItem): Boolean {
    return runCatching {
        val bytes = when {
            item.inputPath.isNotEmpty() && File(item.inputPath).canRead() -> {
                File(item.inputPath).inputStream().use { it.readNBytes(256 * 1024) }
            }
            item.contentUri != null -> {
                GalleryStorage.openOriginalInputStream(context, item.contentUri)?.use { it.readNBytes(256 * 1024) }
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
            }
        } catch (_: Throwable) {
            // Fall through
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

private fun formatSize(bytes: ULong): String {
    val kb = bytes.toDouble() / 1024.0
    return if (kb >= 1024.0) {
        String.format(Locale.US, "%.2f MB", kb / 1024.0)
    } else {
        "${bytes / 1024u} KB"
    }
}

private fun friendlyKindLabel(item: MediaTaskItem, isZh: Boolean): String {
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
private fun kindSummary(item: MediaTaskItem): String {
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
