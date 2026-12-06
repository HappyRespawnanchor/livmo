package com.livmo.app.media

import android.content.ContentUris
import android.content.Context
import android.provider.MediaStore
import org.json.JSONArray
import org.json.JSONObject
import uniffi.livmo_ffi.FfiInspectReport
import uniffi.livmo_ffi.FfiMediaKind
import java.io.File

data class CachedVideoEntry(
    val mediaId: Long,
    val dateModified: Long,
    val size: Long,
    val displayName: String,
    val filePath: String?,
    val stemKey: String,
    val assetId: String?,
)

data class CachedImageEntry(
    val mediaId: Long,
    val dateAdded: Long,
    val dateModified: Long,
    val size: Long,
    val displayName: String,
    val filePath: String?,
    val stemKey: String,
    val kindName: String,
    val imageFormat: String?,
    val motionVersion: String?,
    val assetId: String?,
    val videoOffset: Long?,
    val videoLength: Long?,
    val presentationTimestampUs: Long?,
    val hasStillImageTime: Boolean,
    val fileSize: Long,
)

data class GalleryIndexSnapshot(
    val videos: Map<Long, CachedVideoEntry> = emptyMap(),
    val images: Map<Long, CachedImageEntry> = emptyMap(),
)

/**
 * Atomic JSON cache for MediaStore inspection results so large photo libraries only inspect
 * newly added or modified files on subsequent launches and refreshes.
 */
object GalleryIndexCache {

    private const val CACHE_VERSION = 2
    private const val CACHE_FILE_NAME = "gallery_index_v2.json"
    private const val LEGACY_CACHE_FILE_NAME = "gallery_index_v1.json"
    private val ioLock = Any()

    fun cacheFileSizeBytes(context: Context): Long = synchronized(ioLock) {
        val file = File(context.filesDir, CACHE_FILE_NAME)
        if (file.exists()) file.length() else 0L
    }

    fun clear(context: Context) = synchronized(ioLock) {
        File(context.filesDir, CACHE_FILE_NAME).delete()
        File(context.filesDir, "$CACHE_FILE_NAME.tmp").delete()
        File(context.filesDir, LEGACY_CACHE_FILE_NAME).delete()
    }

    fun load(context: Context): GalleryIndexSnapshot = synchronized(ioLock) {
        File(context.filesDir, LEGACY_CACHE_FILE_NAME).delete()
        val file = File(context.filesDir, CACHE_FILE_NAME)
        if (!file.exists()) return GalleryIndexSnapshot()

        return runCatching {
            val root = JSONObject(file.readText())
            if (root.optInt("version", -1) != CACHE_VERSION) {
                return GalleryIndexSnapshot()
            }

            val videos = HashMap<Long, CachedVideoEntry>()
            val videosArray = root.optJSONArray("videos") ?: JSONArray()
            for (i in 0 until videosArray.length()) {
                val obj = videosArray.optJSONObject(i) ?: continue
                val id = obj.optLong("id", -1L)
                if (id < 0L) continue
                videos[id] = CachedVideoEntry(
                    mediaId = id,
                    dateModified = obj.optLong("dm", 0L),
                    size = obj.optLong("sz", 0L),
                    displayName = obj.optString("n", ""),
                    filePath = obj.optNullableString("p"),
                    stemKey = obj.optString("sk", ""),
                    assetId = obj.optNullableString("aid"),
                )
            }

            val images = HashMap<Long, CachedImageEntry>()
            val imagesArray = root.optJSONArray("images") ?: JSONArray()
            for (i in 0 until imagesArray.length()) {
                val obj = imagesArray.optJSONObject(i) ?: continue
                val id = obj.optLong("id", -1L)
                if (id < 0L) continue
                val size = obj.optLong("sz", 0L)
                images[id] = CachedImageEntry(
                    mediaId = id,
                    dateAdded = obj.optLong("da", 0L),
                    dateModified = obj.optLong("dm", 0L),
                    size = size,
                    displayName = obj.optString("n", ""),
                    filePath = obj.optNullableString("p"),
                    stemKey = obj.optString("sk", ""),
                    kindName = obj.optString("k", FfiMediaKind.STILL_IMAGE.name),
                    imageFormat = obj.optNullableString("fmt"),
                    motionVersion = obj.optNullableString("mv"),
                    assetId = obj.optNullableString("aid"),
                    videoOffset = obj.optNullableLong("vo"),
                    videoLength = obj.optNullableLong("vl"),
                    presentationTimestampUs = obj.optNullableLong("pts"),
                    hasStillImageTime = obj.optBoolean("sit", false),
                    fileSize = obj.optLong("fs", size),
                )
            }

            GalleryIndexSnapshot(videos = videos, images = images)
        }.getOrElse {
            GalleryIndexSnapshot()
        }
    }

    fun save(context: Context, snapshot: GalleryIndexSnapshot) = synchronized(ioLock) {
        val target = File(context.filesDir, CACHE_FILE_NAME)
        val tmp = File(context.filesDir, "$CACHE_FILE_NAME.tmp")

        val videosArray = JSONArray()
        for (v in snapshot.videos.values) {
            val obj = JSONObject()
            obj.put("id", v.mediaId)
            obj.put("dm", v.dateModified)
            obj.put("sz", v.size)
            obj.put("n", v.displayName)
            if (v.filePath != null) obj.put("p", v.filePath)
            obj.put("sk", v.stemKey)
            if (v.assetId != null) obj.put("aid", v.assetId)
            videosArray.put(obj)
        }

        val imagesArray = JSONArray()
        for (img in snapshot.images.values) {
            val obj = JSONObject()
            obj.put("id", img.mediaId)
            obj.put("da", img.dateAdded)
            obj.put("dm", img.dateModified)
            obj.put("sz", img.size)
            obj.put("n", img.displayName)
            if (img.filePath != null) obj.put("p", img.filePath)
            obj.put("sk", img.stemKey)
            obj.put("k", img.kindName)
            // Keep ordinary still image cache entries compact by omitting optional fields when null/false.
            val isStill = img.kindName == FfiMediaKind.STILL_IMAGE.name
            if (img.imageFormat != null && !isStill) obj.put("fmt", img.imageFormat)
            if (img.motionVersion != null) obj.put("mv", img.motionVersion)
            if (img.assetId != null) obj.put("aid", img.assetId)
            if (img.videoOffset != null) obj.put("vo", img.videoOffset)
            if (img.videoLength != null) obj.put("vl", img.videoLength)
            if (img.presentationTimestampUs != null) obj.put("pts", img.presentationTimestampUs)
            if (img.hasStillImageTime) obj.put("sit", true)
            if (!isStill && img.fileSize != img.size) obj.put("fs", img.fileSize)
            imagesArray.put(obj)
        }

        val root = JSONObject().apply {
            put("version", CACHE_VERSION)
            put("videos", videosArray)
            put("images", imagesArray)
        }

        tmp.writeText(root.toString())
        if (!tmp.renameTo(target)) {
            target.writeText(root.toString())
            tmp.delete()
        }
    }

    fun buildDynamicMediaList(snapshot: GalleryIndexSnapshot): List<ScannedDynamicMedia> {
        val movsByStem = HashMap<String, CachedVideoEntry>(snapshot.videos.size)
        val movsByBareStem = HashMap<String, CachedVideoEntry>(snapshot.videos.size)
        val movsByAssetId = HashMap<String, CachedVideoEntry>(snapshot.videos.size)

        for (video in snapshot.videos.values) {
            if (video.assetId == GalleryScanner.NON_VIVO_MP4_MARKER) continue
            if (video.stemKey.isNotEmpty()) {
                movsByStem.putIfAbsent(video.stemKey, video)
            }
            if (video.displayName.lowercase().endsWith(".mov")) {
                val bare = video.displayName.substringBeforeLast('.').lowercase()
                if (bare.isNotEmpty()) {
                    movsByBareStem.putIfAbsent(bare, video)
                }
            }
            val aid = video.assetId?.lowercase()
            if (!aid.isNullOrEmpty() && video.assetId != GalleryScanner.VIVO_MP4_PAIR_MARKER) {
                movsByAssetId.putIfAbsent(aid, video)
            }
        }

        val results = mutableListOf<ScannedDynamicMedia>()
        for (img in snapshot.images.values) {
            val kind = runCatching { FfiMediaKind.valueOf(img.kindName) }.getOrNull() ?: continue
            when (kind) {
                FfiMediaKind.MOTION_PHOTO -> {
                    results += img.toScannedDynamicMedia(kind = kind, paired = null)
                }
                FfiMediaKind.LIVE_PHOTO_IMAGE, FfiMediaKind.STILL_IMAGE -> {
                    val uuidMatch = img.assetId?.lowercase()?.let { movsByAssetId[it] }
                    val stemMatch = if (img.stemKey.isNotEmpty()) movsByStem[img.stemKey] else null
                    val bareStem = img.displayName.substringBeforeLast('.').lowercase()
                    val bareStemMatch = if (bareStem.isNotEmpty()) movsByBareStem[bareStem] else null
                    val paired = uuidMatch ?: stemMatch ?: bareStemMatch
                    if (paired != null) {
                        results += img.toScannedDynamicMedia(kind = kind, paired = paired)
                    }
                }
                else -> Unit
            }
        }
        results.sortWith(
            compareByDescending<ScannedDynamicMedia> { it.dateAdded }
                .thenByDescending { it.id }
        )
        return results
    }

    private fun CachedImageEntry.toScannedDynamicMedia(
        kind: FfiMediaKind,
        paired: CachedVideoEntry?,
    ): ScannedDynamicMedia {
        val contentUri = ContentUris.withAppendedId(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, mediaId)
        val pairedVideoUri = paired?.let {
            ContentUris.withAppendedId(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, it.mediaId)
        }
        val effectiveMotionVersion = motionVersion
            ?: if (paired?.assetId == GalleryScanner.VIVO_MP4_PAIR_MARKER) "vivo_live" else null
        val report = FfiInspectReport(
            path = filePath ?: contentUri.toString(),
            kind = kind,
            imageFormat = imageFormat,
            motionVersion = effectiveMotionVersion,
            assetId = assetId,
            videoOffset = videoOffset?.toULong(),
            videoLength = videoLength?.toULong(),
            presentationTimestampUs = presentationTimestampUs,
            hasStillImageTime = hasStillImageTime,
            fileSize = fileSize.coerceAtLeast(0L).toULong(),
        )
        return ScannedDynamicMedia(
            id = "ms_$mediaId",
            contentUri = contentUri,
            filePath = filePath,
            displayName = displayName,
            dateAdded = dateAdded,
            report = report,
            pairedVideoPath = paired?.filePath,
            pairedVideoUri = pairedVideoUri,
        )
    }

    private fun JSONObject.optNullableString(key: String): String? =
        if (has(key) && !isNull(key)) optString(key).takeIf { it.isNotEmpty() } else null

    private fun JSONObject.optNullableLong(key: String): Long? =
        if (has(key) && !isNull(key)) optLong(key) else null
}
