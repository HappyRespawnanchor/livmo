package com.livmo.app.media

import android.content.ContentUris
import android.content.Context
import android.net.Uri
import android.provider.MediaStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import uniffi.livmo_ffi.FfiInspectReport
import uniffi.livmo_ffi.FfiMediaKind
import uniffi.livmo_ffi.inspectFile
import java.io.File
import java.io.FileInputStream
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger

data class ScannedDynamicMedia(
    val id: String,
    val contentUri: Uri,
    val filePath: String?,
    val displayName: String,
    val dateAdded: Long = 0L,
    val report: FfiInspectReport,
    val pairedVideoPath: String?,
    val pairedVideoUri: Uri? = null,
)

private data class MediaStoreVideoRow(
    val mediaId: Long,
    val displayName: String,
    val dataPath: String?,
    val dateModified: Long,
    val size: Long,
    val stemKey: String,
)

private data class MediaStoreImageRow(
    val mediaId: Long,
    val displayName: String,
    val dataPath: String?,
    val dateAdded: Long,
    val dateModified: Long,
    val size: Long,
    val stemKey: String,
)

/**
 * Incrementally scans the device gallery via MediaStore + persistent index cache so large
 * photo libraries only inspect newly added or modified files with bounded concurrency.
 */
object GalleryScanner {

    private const val MIN_CANDIDATE_IMAGE_BYTES = 16_384L
    private const val PARALLEL_WORKERS = 6
    private const val PROGRESS_CHUNK_SIZE = 48
    private const val CHECKPOINT_INTERVAL = 300
    private const val PRECHECK_HEAD_BYTES = 131_072
    private const val PRECHECK_TAIL_BYTES = 4096
    private const val VIVO_MP4_TAIL_BYTES = 4096
    private const val MAX_VIVO_MP4_BYTES = 67_108_864L // 64 MiB

    internal const val VIVO_MP4_PAIR_MARKER = "__vivo_live_mp4__"
    internal const val NON_VIVO_MP4_MARKER = "__not_vivo_mp4__"

    private val VIVO_EXT_BYTES = "vivoMediaExtInfo".toByteArray(Charsets.US_ASCII)
    private val VIVO_LIVE_PHOTO_BYTES = "live_photo".toByteArray(Charsets.US_ASCII)
    private val VIVO_CAM_LIVEPHOTO_BYTES = "com.android.camera.livephoto".toByteArray(Charsets.US_ASCII)
    private val VIVO_LIVEPHOTO_ID_REGEX = Regex("\"com\\.android\\.camera\\.livephoto\"\\s*:\\s*\"([^\"]+)\"")

    private val HEAD_SIGNATURES = listOf(
        "MotionPhoto",
        "MicroVideo",
        "VCamera",
        "OpCamera",
        "Apple iOS",
        "mpvd",
        "sefd",
        "MotionPhoto_Data",
    ).map { it.toByteArray(Charsets.US_ASCII) }

    private val TAIL_SIGNATURES = listOf(
        "LIVE_",
        "SEFT",
        "MotionPhoto_Data",
        "vivoMediaExtInfo",
    ).map { it.toByteArray(Charsets.US_ASCII) }

    suspend fun scanIncremental(
        context: Context,
        tempCacheDir: File,
        initialSnapshot: GalleryIndexSnapshot,
        onProgress: (scannedNew: Int, totalNew: Int, totalFound: Int) -> Unit,
        onPartialResults: (List<ScannedDynamicMedia>) -> Unit,
    ): Pair<GalleryIndexSnapshot, List<ScannedDynamicMedia>> {
        val resolver = context.contentResolver
        if (!tempCacheDir.exists()) tempCacheDir.mkdirs()

        // 1. Query .mov and small .mp4 video candidates and diff against cached index
        val videoMap = ConcurrentHashMap<Long, CachedVideoEntry>()
        val pendingVideos = mutableListOf<MediaStoreVideoRow>()
        val pendingMp4s = mutableListOf<MediaStoreVideoRow>()

        val videoSelection =
            "((${MediaStore.Video.Media.MIME_TYPE} = ? OR LOWER(${MediaStore.Video.Media.DISPLAY_NAME}) LIKE '%.mov') " +
                "OR (LOWER(${MediaStore.Video.Media.DISPLAY_NAME}) LIKE '%.mp4' AND ${MediaStore.Video.Media.SIZE} <= $MAX_VIVO_MP4_BYTES)) " +
                "AND ${MediaStore.Video.Media.SIZE} > 0"
        val videoProjection = arrayOf(
            MediaStore.Video.Media._ID,
            MediaStore.Video.Media.DISPLAY_NAME,
            MediaStore.Video.Media.DATA,
            MediaStore.Video.Media.DATE_MODIFIED,
            MediaStore.Video.Media.SIZE,
            MediaStore.MediaColumns.RELATIVE_PATH,
        )

        resolver.query(
            MediaStore.Video.Media.EXTERNAL_CONTENT_URI,
            videoProjection,
            videoSelection,
            arrayOf("video/quicktime"),
            "${MediaStore.Video.Media.DATE_ADDED} DESC"
        )?.use { cursor ->
            val idCol = cursor.getColumnIndexOrThrow(MediaStore.Video.Media._ID)
            val nameCol = cursor.getColumnIndexOrThrow(MediaStore.Video.Media.DISPLAY_NAME)
            val dataCol = cursor.getColumnIndex(MediaStore.Video.Media.DATA)
            val modCol = cursor.getColumnIndex(MediaStore.Video.Media.DATE_MODIFIED)
            val sizeCol = cursor.getColumnIndex(MediaStore.Video.Media.SIZE)
            val relCol = cursor.getColumnIndex(MediaStore.MediaColumns.RELATIVE_PATH)

            while (cursor.moveToNext()) {
                currentCoroutineContext().ensureActive()
                val name = cursor.getString(nameCol) ?: continue
                val lowerName = name.lowercase()
                val isMov = lowerName.endsWith(".mov")
                val isMp4 = lowerName.endsWith(".mp4")
                if (!isMov && !isMp4) continue
                val vidId = cursor.getLong(idCol)
                val size = if (sizeCol >= 0) cursor.getLong(sizeCol) else 0L
                val dateModified = if (modCol >= 0) cursor.getLong(modCol) else 0L
                val dataPath = if (dataCol >= 0) cursor.getString(dataCol) else null
                val relPath = if (relCol >= 0) cursor.getString(relCol) else null
                val stemKey = computeStemKey(name, relPath, dataPath)

                val cached = initialSnapshot.videos[vidId]
                if (cached != null && cached.dateModified == dateModified && cached.size == size) {
                    videoMap[vidId] = if (cached.stemKey == stemKey) cached else cached.copy(stemKey = stemKey)
                } else {
                    val row = MediaStoreVideoRow(
                        mediaId = vidId,
                        displayName = name,
                        dataPath = dataPath,
                        dateModified = dateModified,
                        size = size,
                        stemKey = stemKey,
                    )
                    if (isMov) {
                        pendingVideos += row
                    } else {
                        pendingMp4s += row
                    }
                }
            }
        }

        if (pendingVideos.isNotEmpty()) {
            val semaphore = Semaphore(PARALLEL_WORKERS)
            coroutineScope {
                pendingVideos.chunked(PROGRESS_CHUNK_SIZE).forEach { chunk ->
                    currentCoroutineContext().ensureActive()
                    chunk.map { row ->
                        async(Dispatchers.IO) {
                            semaphore.withPermit {
                                val uri = ContentUris.withAppendedId(
                                    MediaStore.Video.Media.EXTERNAL_CONTENT_URI,
                                    row.mediaId
                                )
                                val (readablePath, report) = inspectMediaSafely(
                                    context = context,
                                    uri = uri,
                                    dataPath = row.dataPath,
                                    displayName = row.displayName,
                                    tempCacheDir = tempCacheDir,
                                )
                                videoMap[row.mediaId] = CachedVideoEntry(
                                    mediaId = row.mediaId,
                                    dateModified = row.dateModified,
                                    size = row.size,
                                    displayName = row.displayName,
                                    filePath = readablePath,
                                    stemKey = row.stemKey,
                                    assetId = report?.assetId,
                                )
                            }
                        }
                    }.awaitAll()
                }
            }
        }

        // Quick lookup sets for counting Live Photo pairings as image chunks complete
        val movStems = HashSet<String>(videoMap.size)
        val movBareStems = HashSet<String>(videoMap.size)
        val movAssetIds = HashSet<String>(videoMap.size)
        for (video in videoMap.values) {
            if (video.assetId == NON_VIVO_MP4_MARKER) continue
            if (video.stemKey.isNotEmpty()) movStems += video.stemKey
            if (video.displayName.lowercase().endsWith(".mov")) {
                val bare = video.displayName.substringBeforeLast('.').lowercase()
                if (bare.isNotEmpty()) movBareStems += bare
            }
            val aid = video.assetId?.lowercase()
            if (!aid.isNullOrEmpty() && video.assetId != VIVO_MP4_PAIR_MARKER) {
                movAssetIds += aid
            }
        }

        // 2. Query candidate image rows (excluding PNG/GIF/WebP/tiny thumbnails in SQL)
        val imageMap = ConcurrentHashMap<Long, CachedImageEntry>()
        val pendingImages = mutableListOf<MediaStoreImageRow>()
        val allImageStems = HashSet<String>()
        val dynamicCount = AtomicInteger(0)

        val imageSelection =
            "${MediaStore.Images.Media.MIME_TYPE} IN ('image/jpeg', 'image/jpg', 'image/heic', 'image/heif', 'image/avif') AND ${MediaStore.Images.Media.SIZE} >= $MIN_CANDIDATE_IMAGE_BYTES"
        val imageProjection = arrayOf(
            MediaStore.Images.Media._ID,
            MediaStore.Images.Media.DISPLAY_NAME,
            MediaStore.Images.Media.DATA,
            MediaStore.Images.Media.DATE_ADDED,
            MediaStore.Images.Media.DATE_MODIFIED,
            MediaStore.Images.Media.SIZE,
            MediaStore.MediaColumns.RELATIVE_PATH,
        )

        resolver.query(
            MediaStore.Images.Media.EXTERNAL_CONTENT_URI,
            imageProjection,
            imageSelection,
            null,
            "${MediaStore.Images.Media.DATE_ADDED} DESC"
        )?.use { cursor ->
            val idCol = cursor.getColumnIndexOrThrow(MediaStore.Images.Media._ID)
            val nameCol = cursor.getColumnIndexOrThrow(MediaStore.Images.Media.DISPLAY_NAME)
            val dataCol = cursor.getColumnIndex(MediaStore.Images.Media.DATA)
            val addedCol = cursor.getColumnIndex(MediaStore.Images.Media.DATE_ADDED)
            val modCol = cursor.getColumnIndex(MediaStore.Images.Media.DATE_MODIFIED)
            val sizeCol = cursor.getColumnIndex(MediaStore.Images.Media.SIZE)
            val relCol = cursor.getColumnIndex(MediaStore.MediaColumns.RELATIVE_PATH)

            while (cursor.moveToNext()) {
                currentCoroutineContext().ensureActive()
                val imgId = cursor.getLong(idCol)
                val name = cursor.getString(nameCol) ?: "image_$imgId"
                val dataPath = if (dataCol >= 0) cursor.getString(dataCol) else null
                val dateAdded = if (addedCol >= 0) cursor.getLong(addedCol) else 0L
                val dateModified = if (modCol >= 0) cursor.getLong(modCol) else 0L
                val size = if (sizeCol >= 0) cursor.getLong(sizeCol) else 0L
                val relPath = if (relCol >= 0) cursor.getString(relCol) else null
                val stemKey = computeStemKey(name, relPath, dataPath)
                if (stemKey.isNotEmpty()) allImageStems += stemKey

                val cached = initialSnapshot.images[imgId]
                if (cached != null && cached.dateModified == dateModified && cached.size == size) {
                    val entry = if (cached.stemKey == stemKey) cached else cached.copy(stemKey = stemKey)
                    imageMap[imgId] = entry
                    if (isDynamicEntry(entry, movStems, movBareStems, movAssetIds)) {
                        dynamicCount.incrementAndGet()
                    }
                } else {
                    pendingImages += MediaStoreImageRow(
                        mediaId = imgId,
                        displayName = name,
                        dataPath = dataPath,
                        dateAdded = dateAdded,
                        dateModified = dateModified,
                        size = size,
                        stemKey = stemKey,
                    )
                }
            }
        }

        // 2b. Check small .mp4 files ONLY if they share a stem with an image (old vivo .jpg + .mp4 pairs)
        val matchedMp4s = pendingMp4s.filter { it.stemKey.isNotEmpty() && allImageStems.contains(it.stemKey) }
        if (matchedMp4s.isNotEmpty()) {
            val semaphore = Semaphore(PARALLEL_WORKERS)
            coroutineScope {
                matchedMp4s.map { row ->
                    async(Dispatchers.IO) {
                        semaphore.withPermit {
                            val uri = ContentUris.withAppendedId(
                                MediaStore.Video.Media.EXTERNAL_CONTENT_URI,
                                row.mediaId
                            )
                            val isVivo = precheckVivoLiveMp4(context, uri, row.dataPath)
                            val readablePath = row.dataPath?.takeIf { File(it).canRead() }
                            videoMap[row.mediaId] = CachedVideoEntry(
                                mediaId = row.mediaId,
                                dateModified = row.dateModified,
                                size = row.size,
                                displayName = row.displayName,
                                filePath = readablePath,
                                stemKey = row.stemKey,
                                assetId = if (isVivo) VIVO_MP4_PAIR_MARKER else NON_VIVO_MP4_MARKER,
                            )
                            if (isVivo) {
                                synchronized(movStems) { movStems += row.stemKey }
                            }
                        }
                    }
                }.awaitAll()
            }
            // Recount dynamicCount if any already-cached still images now pair with a newly detected vivo .mp4
            if (movStems.isNotEmpty() || movBareStems.isNotEmpty()) {
                var recounted = 0
                for (entry in imageMap.values) {
                    if (isDynamicEntry(entry, movStems, movBareStems, movAssetIds)) recounted++
                }
                dynamicCount.set(recounted)
            }
        }

        val hadChanges =
            videoMap != initialSnapshot.videos || imageMap != initialSnapshot.images

        // Fast path: nothing new/modified/deleted in MediaStore -> 0 file opens!
        if (pendingVideos.isEmpty() && pendingMp4s.isEmpty() && pendingImages.isEmpty() && !hadChanges) {
            val existingList = GalleryIndexCache.buildDynamicMediaList(initialSnapshot)
            return initialSnapshot to existingList
        }

        // Fast path: only deletions or .mov index changes -> rebuild and save without re-inspecting images
        if (pendingImages.isEmpty()) {
            val updatedSnapshot = GalleryIndexSnapshot(
                videos = HashMap(videoMap),
                images = HashMap(imageMap),
            )
            GalleryIndexCache.save(context, updatedSnapshot)
            val updatedList = GalleryIndexCache.buildDynamicMediaList(updatedSnapshot)
            return updatedSnapshot to updatedList
        }

        // 3. Inspect new/modified images newest-first with bounded parallelism and progressive UI updates
        val totalNew = pendingImages.size
        var scannedNew = 0
        var sinceLastCheckpoint = 0
        val semaphore = Semaphore(PARALLEL_WORKERS)

        coroutineScope {
            pendingImages.chunked(PROGRESS_CHUNK_SIZE).forEachIndexed { chunkIdx, chunk ->
                currentCoroutineContext().ensureActive()
                val foundInChunk = chunk.map { row ->
                    async(Dispatchers.IO) {
                        semaphore.withPermit {
                            val uri = ContentUris.withAppendedId(
                                MediaStore.Images.Media.EXTERNAL_CONTENT_URI,
                                row.mediaId
                            )
                            val bareStem = row.displayName.substringBeforeLast('.').lowercase()
                            val lowerName = row.displayName.lowercase()
                            val isHeicCandidate = lowerName.endsWith(".heic") || lowerName.endsWith(".heif")
                            val (readablePath, report) = if (
                                movStems.contains(row.stemKey) ||
                                (bareStem.isNotEmpty() && movBareStems.contains(bareStem)) ||
                                (movAssetIds.isNotEmpty() && isHeicCandidate) ||
                                precheckDynamicSignature(context, uri, row.dataPath)
                            ) {
                                inspectMediaSafely(
                                    context = context,
                                    uri = uri,
                                    dataPath = row.dataPath,
                                    displayName = row.displayName,
                                    tempCacheDir = tempCacheDir,
                                )
                            } else {
                                row.dataPath?.takeIf { File(it).canRead() } to null
                            }
                            val entry = if (report != null) {
                                CachedImageEntry(
                                    mediaId = row.mediaId,
                                    dateAdded = row.dateAdded,
                                    dateModified = row.dateModified,
                                    size = row.size,
                                    displayName = row.displayName,
                                    filePath = readablePath,
                                    stemKey = row.stemKey,
                                    kindName = report.kind.name,
                                    imageFormat = report.imageFormat,
                                    motionVersion = report.motionVersion,
                                    assetId = report.assetId,
                                    videoOffset = report.videoOffset?.toLong(),
                                    videoLength = report.videoLength?.toLong(),
                                    presentationTimestampUs = report.presentationTimestampUs,
                                    hasStillImageTime = report.hasStillImageTime,
                                    fileSize = report.fileSize.toLong(),
                                )
                            } else {
                                CachedImageEntry(
                                    mediaId = row.mediaId,
                                    dateAdded = row.dateAdded,
                                    dateModified = row.dateModified,
                                    size = row.size,
                                    displayName = row.displayName,
                                    filePath = readablePath,
                                    stemKey = row.stemKey,
                                    kindName = FfiMediaKind.STILL_IMAGE.name,
                                    imageFormat = null,
                                    motionVersion = null,
                                    assetId = null,
                                    videoOffset = null,
                                    videoLength = null,
                                    presentationTimestampUs = null,
                                    hasStillImageTime = false,
                                    fileSize = row.size,
                                )
                            }
                            imageMap[row.mediaId] = entry
                            if (isDynamicEntry(entry, movStems, movBareStems, movAssetIds)) {
                                dynamicCount.incrementAndGet()
                                true
                            } else {
                                false
                            }
                        }
                    }
                }.awaitAll()

                scannedNew += chunk.size
                sinceLastCheckpoint += chunk.size
                val foundCount = dynamicCount.get()
                onProgress(scannedNew, totalNew, foundCount)

                if (foundInChunk.any { it } || chunkIdx == 0) {
                    val partialSnapshot = GalleryIndexSnapshot(
                        videos = HashMap(videoMap),
                        images = HashMap(imageMap),
                    )
                    onPartialResults(GalleryIndexCache.buildDynamicMediaList(partialSnapshot))
                }

                if (sinceLastCheckpoint >= CHECKPOINT_INTERVAL) {
                    sinceLastCheckpoint = 0
                    val checkpointSnapshot = GalleryIndexSnapshot(
                        videos = HashMap(videoMap),
                        images = HashMap(imageMap),
                    )
                    GalleryIndexCache.save(context, checkpointSnapshot)
                }
            }
        }

        val finalSnapshot = GalleryIndexSnapshot(
            videos = HashMap(videoMap),
            images = HashMap(imageMap),
        )
        GalleryIndexCache.save(context, finalSnapshot)
        val finalList = GalleryIndexCache.buildDynamicMediaList(finalSnapshot)
        return finalSnapshot to finalList
    }

    private fun isDynamicEntry(
        entry: CachedImageEntry,
        movStems: Set<String>,
        movBareStems: Set<String>,
        movAssetIds: Set<String>,
    ): Boolean {
        return when (entry.kindName) {
            FfiMediaKind.MOTION_PHOTO.name -> true
            FfiMediaKind.LIVE_PHOTO_IMAGE.name, FfiMediaKind.STILL_IMAGE.name -> {
                val aid = entry.assetId?.lowercase()
                val bareStem = entry.displayName.substringBeforeLast('.').lowercase()
                (!aid.isNullOrEmpty() && movAssetIds.contains(aid)) ||
                    (entry.stemKey.isNotEmpty() && movStems.contains(entry.stemKey)) ||
                    (bareStem.isNotEmpty() && movBareStems.contains(bareStem))
            }
            else -> false
        }
    }

    private fun computeStemKey(
        displayName: String,
        relativePath: String?,
        dataPath: String?,
    ): String {
        val dirKey = when {
            !relativePath.isNullOrBlank() -> relativePath.trimEnd('/').lowercase()
            !dataPath.isNullOrBlank() -> File(dataPath).parentFile?.absolutePath.orEmpty().trimEnd('/').lowercase()
            else -> ""
        }
        val stem = displayName.substringBeforeLast('.').lowercase()
        return "$dirKey::$stem"
    }

    private fun precheckDynamicSignature(
        context: Context,
        uri: Uri,
        dataPath: String?,
    ): Boolean {
        if (!dataPath.isNullOrBlank()) {
            val f = File(dataPath)
            if (f.canRead()) {
                return runCatching {
                    RandomAccessFile(f, "r").use { raf ->
                        val len = raf.length()
                        if (len <= 0L) return@use true
                        val headLen = minOf(len, PRECHECK_HEAD_BYTES.toLong()).toInt()
                        val head = ByteArray(headLen)
                        raf.readFully(head)
                        if (containsAnySignature(head, HEAD_SIGNATURES)) return@use true
                        if (len <= PRECHECK_HEAD_BYTES) {
                            return@use containsAnySignature(head, TAIL_SIGNATURES)
                        }
                        val tailLen = minOf(len, PRECHECK_TAIL_BYTES.toLong()).toInt()
                        val tail = ByteArray(tailLen)
                        raf.seek(len - tailLen)
                        raf.readFully(tail)
                        containsAnySignature(tail, TAIL_SIGNATURES)
                    }
                }.getOrDefault(true)
            }
        }

        return runCatching {
            GalleryStorage.openOriginalFileDescriptor(context, uri)?.use { pfd ->
                FileInputStream(pfd.fileDescriptor).channel.use { ch ->
                    val len = ch.size()
                    if (len <= 0L) return@use true
                    val headLen = minOf(len, PRECHECK_HEAD_BYTES.toLong()).toInt()
                    val headBuf = ByteBuffer.allocate(headLen)
                    while (headBuf.hasRemaining()) {
                        if (ch.read(headBuf) <= 0) break
                    }
                    val head = headBuf.array().copyOf(headBuf.position())
                    if (head.isEmpty()) return@use true
                    if (containsAnySignature(head, HEAD_SIGNATURES)) return@use true
                    if (len <= PRECHECK_HEAD_BYTES) {
                        return@use containsAnySignature(head, TAIL_SIGNATURES)
                    }
                    val tailLen = minOf(len, PRECHECK_TAIL_BYTES.toLong()).toInt()
                    ch.position(len - tailLen)
                    val tailBuf = ByteBuffer.allocate(tailLen)
                    while (tailBuf.hasRemaining()) {
                        if (ch.read(tailBuf) <= 0) break
                    }
                    val tail = tailBuf.array().copyOf(tailBuf.position())
                    if (tail.isEmpty()) return@use true
                    containsAnySignature(tail, TAIL_SIGNATURES)
                }
            } ?: true
        }.getOrDefault(true)
    }

    private fun precheckVivoLiveMp4(
        context: Context,
        uri: Uri,
        dataPath: String?,
    ): Boolean {
        fun hasVivoLiveTag(tail: ByteArray): Boolean {
            return indexOfBytes(tail, VIVO_EXT_BYTES) >= 0 &&
                (indexOfBytes(tail, VIVO_LIVE_PHOTO_BYTES) >= 0 ||
                    indexOfBytes(tail, VIVO_CAM_LIVEPHOTO_BYTES) >= 0)
        }

        if (!dataPath.isNullOrBlank()) {
            val f = File(dataPath)
            if (f.canRead()) {
                return runCatching {
                    RandomAccessFile(f, "r").use { raf ->
                        val len = raf.length()
                        val tailLen = minOf(len, VIVO_MP4_TAIL_BYTES.toLong()).toInt()
                        val tail = ByteArray(tailLen)
                        raf.seek(len - tailLen)
                        raf.readFully(tail)
                        hasVivoLiveTag(tail)
                    }
                }.getOrDefault(false)
            }
        }

        return runCatching {
            context.contentResolver.openFileDescriptor(uri, "r")?.use { pfd ->
                FileInputStream(pfd.fileDescriptor).channel.use { ch ->
                    val len = ch.size()
                    val tailLen = minOf(len, VIVO_MP4_TAIL_BYTES.toLong()).toInt()
                    val tailBuf = ByteBuffer.allocate(tailLen)
                    ch.position(len - tailLen)
                    while (tailBuf.hasRemaining()) {
                        if (ch.read(tailBuf) <= 0) break
                    }
                    hasVivoLiveTag(tailBuf.array().copyOf(tailBuf.position()))
                }
            } ?: false
        }.getOrDefault(false)
    }

    private fun containsAnySignature(data: ByteArray, signatures: List<ByteArray>): Boolean {
        for (sig in signatures) {
            if (indexOfBytes(data, sig) >= 0) return true
        }
        return false
    }

    private fun indexOfBytes(haystack: ByteArray, needle: ByteArray): Int {
        if (needle.isEmpty() || haystack.size < needle.size) return -1
        val limit = haystack.size - needle.size
        val first = needle[0]
        var i = 0
        while (i <= limit) {
            if (haystack[i] == first) {
                var j = 1
                while (j < needle.size && haystack[i + j] == needle[j]) {
                    j++
                }
                if (j == needle.size) return i
            }
            i++
        }
        return -1
    }

    internal fun extractVivoLivePhotoId(file: File): String? {
        if (!file.isFile || !file.canRead()) return null
        return runCatching {
            RandomAccessFile(file, "r").use { raf ->
                val len = raf.length()
                if (len <= 0L) return@use null
                val tailLen = minOf(len, VIVO_MP4_TAIL_BYTES.toLong()).toInt()
                val tail = ByteArray(tailLen)
                raf.seek(len - tailLen)
                raf.readFully(tail)
                extractVivoLivePhotoIdFromBytes(tail)
            }
        }.getOrNull()
    }

    internal fun extractVivoLivePhotoIdFromBytes(bytes: ByteArray): String? {
        if (indexOfBytes(bytes, VIVO_CAM_LIVEPHOTO_BYTES) < 0) return null
        val text = String(bytes, Charsets.ISO_8859_1)
        val match = VIVO_LIVEPHOTO_ID_REGEX.find(text)?.groupValues?.getOrNull(1)?.trim()
        if (match.isNullOrEmpty() || match.startsWith("motionphoto")) return null
        return match
    }

    internal fun isVivoLiveMp4File(file: File): Boolean {
        if (!file.isFile || !file.canRead()) return false
        return runCatching {
            RandomAccessFile(file, "r").use { raf ->
                val len = raf.length()
                if (len <= 0L) return@use false
                val tailLen = minOf(len, VIVO_MP4_TAIL_BYTES.toLong()).toInt()
                val tail = ByteArray(tailLen)
                raf.seek(len - tailLen)
                raf.readFully(tail)
                indexOfBytes(tail, VIVO_EXT_BYTES) >= 0 &&
                    (indexOfBytes(tail, VIVO_LIVE_PHOTO_BYTES) >= 0 ||
                        indexOfBytes(tail, VIVO_CAM_LIVEPHOTO_BYTES) >= 0)
            }
        }.getOrDefault(false)
    }

    private fun inspectMediaSafely(
        context: Context,
        uri: Uri,
        dataPath: String?,
        displayName: String,
        tempCacheDir: File,
    ): Pair<String?, FfiInspectReport?> {
        if (!dataPath.isNullOrBlank() && File(dataPath).canRead()) {
            val report = runCatching { inspectFile(dataPath) }.getOrNull()
            if (report != null) {
                return dataPath to report
            }
        }

        var tempFile: File? = null
        return try {
            val ext = displayName.substringAfterLast('.', "").takeIf { it.isNotEmpty() }?.let { ".$it" }.orEmpty()
            tempFile = File.createTempFile("scan_", ext, tempCacheDir)
            GalleryStorage.openOriginalInputStream(context, uri)?.use { input ->
                tempFile.outputStream().use { output ->
                    input.copyTo(output)
                }
            } ?: return null to null
            val report = runCatching { inspectFile(tempFile.absolutePath) }.getOrNull()
            null to report
        } catch (_: Throwable) {
            null to null
        } finally {
            tempFile?.delete()
        }
    }
}
