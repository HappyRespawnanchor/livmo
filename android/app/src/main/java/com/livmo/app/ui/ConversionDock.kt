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
internal fun targetFormatLabel(fmt: TargetFormat): String = when (fmt) {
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
internal fun ConversionBottomDock(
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
internal fun StatusBannerStrip(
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


