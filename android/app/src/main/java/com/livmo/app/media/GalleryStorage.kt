package com.livmo.app.media

import android.Manifest
import android.content.ContentValues
import android.content.Context
import android.content.pm.PackageManager
import android.media.ExifInterface
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.provider.OpenableColumns
import androidx.core.content.ContextCompat
import java.io.File
import java.io.InputStream
import java.text.SimpleDateFormat
import java.util.Locale
import java.util.TimeZone

/**
 * Handles zero-permission file import (from System Photo Picker / SAF) into app cache
 * and Scoped Storage MediaStore export (Android 10+ requires zero storage permissions).
 */
object GalleryStorage {

    fun openOriginalFileDescriptor(context: Context, uri: Uri): android.os.ParcelFileDescriptor? {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q &&
            uri.authority == MediaStore.AUTHORITY &&
            ContextCompat.checkSelfPermission(context, Manifest.permission.ACCESS_MEDIA_LOCATION) ==
            PackageManager.PERMISSION_GRANTED
        ) {
            runCatching {
                val originalUri = MediaStore.setRequireOriginal(uri)
                context.contentResolver.openFileDescriptor(originalUri, "r")?.let { return it }
            }
        }
        return context.contentResolver.openFileDescriptor(uri, "r")
    }

    fun openOriginalInputStream(context: Context, uri: Uri): InputStream? {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q &&
            uri.authority == MediaStore.AUTHORITY &&
            ContextCompat.checkSelfPermission(context, Manifest.permission.ACCESS_MEDIA_LOCATION) ==
            PackageManager.PERMISSION_GRANTED
        ) {
            runCatching {
                val originalUri = MediaStore.setRequireOriginal(uri)
                context.contentResolver.openInputStream(originalUri)?.let { return it }
            }
        }
        return context.contentResolver.openInputStream(uri)
    }

    fun importUriToCache(context: Context, uri: Uri, batchDir: File): File {
        if (!batchDir.exists()) batchDir.mkdirs()
        val displayName = resolveDisplayName(context, uri)
            ?: "media_${System.currentTimeMillis()}"
        var target = File(batchDir, sanitizeName(displayName))
        if (target.exists()) {
            val base = target.nameWithoutExtension
            val ext = target.extension
            val suffix = System.nanoTime() % 100_000
            target = File(
                batchDir,
                if (ext.isNotEmpty()) "${base}_$suffix.$ext" else "${base}_$suffix"
            )
        }
        openOriginalInputStream(context, uri)?.use { input ->
            target.outputStream().use { output ->
                input.copyTo(output)
            }
        } ?: error("Unable to open selected URI: $uri")
        return target
    }

    fun resolveDateTakenMs(context: Context, uri: Uri?, filePath: String?): Long? {
        if (uri != null && uri.authority == MediaStore.AUTHORITY) {
            val cols = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                arrayOf(MediaStore.MediaColumns.DATE_TAKEN, MediaStore.MediaColumns.DATE_ADDED)
            } else {
                arrayOf(MediaStore.MediaColumns.DATE_ADDED)
            }
            runCatching {
                context.contentResolver.query(uri, cols, null, null, null)?.use { c ->
                    if (c.moveToFirst()) {
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                            val dtIdx = c.getColumnIndex(MediaStore.MediaColumns.DATE_TAKEN)
                            if (dtIdx >= 0) {
                                val dt = c.getLong(dtIdx)
                                if (dt > 0L) return dt
                            }
                        }
                        val daIdx = c.getColumnIndex(MediaStore.MediaColumns.DATE_ADDED)
                        if (daIdx >= 0) {
                            val da = c.getLong(daIdx)
                            if (da > 0L) return da * 1000L
                        }
                    }
                }
            }
        }
        if (!filePath.isNullOrBlank()) {
            runCatching {
                val exif = ExifInterface(filePath)
                val raw = exif.getAttribute(ExifInterface.TAG_DATETIME_ORIGINAL)
                    ?: exif.getAttribute(ExifInterface.TAG_DATETIME)
                if (!raw.isNullOrBlank()) {
                    val parser = SimpleDateFormat("yyyy:MM:dd HH:mm:ss", Locale.US)
                    val offset = exif.getAttribute(ExifInterface.TAG_OFFSET_TIME_ORIGINAL)
                        ?: exif.getAttribute(ExifInterface.TAG_OFFSET_TIME)
                    if (!offset.isNullOrBlank()) {
                        parser.timeZone = TimeZone.getTimeZone("GMT$offset")
                    }
                    parser.parse(raw)?.time?.let { if (it > 0L) return it }
                }
            }
        }
        return null
    }

    fun saveImageToGallery(context: Context, file: File, dateTakenMs: Long? = null): Uri {
        val ext = file.extension.lowercase()
        val mime = when (ext) {
            "heic" -> "image/heic"
            "heif" -> "image/heif"
            else -> "image/jpeg"
        }
        val values = ContentValues().apply {
            put(MediaStore.Images.Media.DISPLAY_NAME, file.name)
            put(MediaStore.Images.Media.MIME_TYPE, mime)
            if (dateTakenMs != null && dateTakenMs > 0L) {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    put(MediaStore.MediaColumns.DATE_TAKEN, dateTakenMs)
                }
                put(MediaStore.MediaColumns.DATE_ADDED, dateTakenMs / 1000L)
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                put(
                    MediaStore.Images.Media.RELATIVE_PATH,
                    "${Environment.DIRECTORY_PICTURES}/Livmo"
                )
                put(MediaStore.Images.Media.IS_PENDING, 1)
            }
        }
        val resolver = context.contentResolver
        val uri = resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
            ?: error("Failed to insert MediaStore image entry")
        try {
            resolver.openOutputStream(uri)?.use { out ->
                file.inputStream().use { it.copyTo(out) }
            } ?: error("Failed to open MediaStore output stream")
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                values.clear()
                values.put(MediaStore.Images.Media.IS_PENDING, 0)
                resolver.update(uri, values, null, null)
            }
            return uri
        } catch (t: Throwable) {
            resolver.delete(uri, null, null)
            throw t
        }
    }

    fun saveVideoToGallery(context: Context, file: File, dateTakenMs: Long? = null): Uri {
        val values = ContentValues().apply {
            put(MediaStore.Video.Media.DISPLAY_NAME, file.name)
            put(MediaStore.Video.Media.MIME_TYPE, "video/quicktime")
            if (dateTakenMs != null && dateTakenMs > 0L) {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    put(MediaStore.MediaColumns.DATE_TAKEN, dateTakenMs)
                }
                put(MediaStore.MediaColumns.DATE_ADDED, dateTakenMs / 1000L)
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                put(
                    MediaStore.Video.Media.RELATIVE_PATH,
                    "${Environment.DIRECTORY_MOVIES}/Livmo"
                )
                put(MediaStore.Video.Media.IS_PENDING, 1)
            }
        }
        val resolver = context.contentResolver
        val uri = resolver.insert(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, values)
            ?: error("Failed to insert MediaStore video entry")
        try {
            resolver.openOutputStream(uri)?.use { out ->
                file.inputStream().use { it.copyTo(out) }
            } ?: error("Failed to open MediaStore output stream")
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                values.clear()
                values.put(MediaStore.Video.Media.IS_PENDING, 0)
                resolver.update(uri, values, null, null)
            }
            return uri
        } catch (t: Throwable) {
            resolver.delete(uri, null, null)
            throw t
        }
    }

    private fun resolveDisplayName(context: Context, uri: Uri): String? {
        context.contentResolver.query(
            uri,
            arrayOf(OpenableColumns.DISPLAY_NAME),
            null,
            null,
            null
        )?.use { cursor ->
            if (cursor.moveToFirst()) {
                val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                if (idx >= 0) return cursor.getString(idx)
            }
        }
        return uri.lastPathSegment?.substringAfterLast('/')
    }

    private fun sanitizeName(name: String): String =
        name.replace(Regex("[/\\\\:*?\"<>|]"), "_")
}
