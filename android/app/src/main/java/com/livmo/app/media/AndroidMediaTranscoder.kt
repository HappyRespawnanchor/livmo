package com.livmo.app.media

import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaExtractor
import android.media.MediaFormat
import android.media.MediaMuxer
import android.os.Build
import uniffi.livmo_ffi.FfiException
import uniffi.livmo_ffi.FfiTranscoder
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.FileInputStream
import java.nio.ByteBuffer
import java.util.concurrent.atomic.AtomicInteger

/**
 * Native Android implementation of [FfiTranscoder]:
 * - Decodes HEIC/HEIF still images via [ImageDecoder] and encodes JPEG (quality 95),
 *   preserving Ultra HDR GainMap on Android 14+ (API 34+) via [Bitmap.getGainmap] /
 *   [Bitmap.compress] with an SDR fallback if GainMap encoding fails.
 * - Copies video streams bit-exact while transcoding incompatible audio (e.g., Apple LPCM)
 *   to AAC via [MediaCodec] + [MediaMuxer].
 */
class AndroidMediaTranscoder(private val cacheDir: File) : FfiTranscoder {

    private val gainMapLossCount = AtomicInteger(0)
    private val heicLock = Any()

    fun resetGainMapLossCount() {
        gainMapLossCount.set(0)
    }

    fun consumeGainMapLossCount(): Int = gainMapLossCount.getAndSet(0)

    override fun heicToJpeg(heicPath: String): ByteArray {
        // Serialize full-resolution HEIC software decodes so 2-way batch concurrency never holds
        // multiple ~190 MB (48 MP ARGB_8888) bitmaps in memory simultaneously.
        synchronized(heicLock) {
            var bitmap: Bitmap? = null
            return try {
                val file = File(heicPath)
                val source = ImageDecoder.createSource(file)
                bitmap = ImageDecoder.decodeBitmap(source) { decoder, _, _ ->
                    decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
                }
                val out = ByteArrayOutputStream()
                var compressed = bitmap.compress(Bitmap.CompressFormat.JPEG, 95, out)
                if (Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                    if (compressed && hasHeicGainMapMarker(file)) {
                        gainMapLossCount.incrementAndGet()
                    }
                } else if (!compressed && bitmap.hasGainmap()) {
                    out.reset()
                    bitmap.gainmap = null
                    compressed = bitmap.compress(Bitmap.CompressFormat.JPEG, 95, out)
                    if (compressed) {
                        gainMapLossCount.incrementAndGet()
                    }
                }
                if (!compressed) {
                    throw FfiException.Message("Failed to compress decoded HEIC bitmap to JPEG")
                }
                out.toByteArray()
            } catch (e: FfiException) {
                throw e
            } catch (_: OutOfMemoryError) {
                throw FfiException.Message("HEIC image resolution is too large for available memory")
            } catch (t: Throwable) {
                throw FfiException.Message("Android HEIC->JPEG failed: ${t.message}")
            } finally {
                bitmap?.recycle()
            }
        }
    }

    private fun hasHeicGainMapMarker(file: File): Boolean {
        return runCatching {
            val maxRead = minOf(file.length(), 256L * 1024L).toInt()
            if (maxRead <= 0) return false
            val buf = ByteArray(maxRead)
            val read = FileInputStream(file).use { it.read(buf) }
            if (read <= 0) return false
            val header = String(buf, 0, read, Charsets.ISO_8859_1)
            header.contains("hdrgainmap") || header.contains("tmap")
        }.getOrDefault(false)
    }

    override fun transcodeAudioToAac(mp4Bytes: ByteArray): ByteArray {
        val id = "${System.currentTimeMillis()}_${System.nanoTime()}"
        val inFile = File(cacheDir, "in_$id.mp4")
        val outFile = File(cacheDir, "out_$id.mp4")
        try {
            inFile.writeBytes(mp4Bytes)
            remuxWithAacAudio(inFile, outFile)
            return outFile.readBytes()
        } catch (e: FfiException) {
            throw e
        } catch (t: Throwable) {
            throw FfiException.Message("Android audio->AAC failed: ${t.message}")
        } finally {
            inFile.delete()
            outFile.delete()
        }
    }

    private fun remuxWithAacAudio(inFile: File, outFile: File) {
        val extractor = MediaExtractor()
        var muxer: MediaMuxer? = null
        var muxerStarted = false

        try {
            extractor.setDataSource(inFile.absolutePath)

            var videoTrackIdx = -1
            var audioTrackIdx = -1
            for (i in 0 until extractor.trackCount) {
                val fmt = extractor.getTrackFormat(i)
                val mime = fmt.getString(MediaFormat.KEY_MIME).orEmpty()
                if (mime.startsWith("video/") && videoTrackIdx == -1) {
                    videoTrackIdx = i
                } else if (mime.startsWith("audio/") && audioTrackIdx == -1) {
                    audioTrackIdx = i
                }
            }
            if (videoTrackIdx == -1) {
                throw FfiException.Message("No video track found in container")
            }

            val videoFmt = extractor.getTrackFormat(videoTrackIdx)
            val trackMaxInput = if (videoFmt.containsKey(MediaFormat.KEY_MAX_INPUT_SIZE)) {
                videoFmt.getInteger(MediaFormat.KEY_MAX_INPUT_SIZE)
            } else {
                0
            }

            val encodedAacPackets = if (audioTrackIdx != -1) {
                runCatching {
                    encodeAudioTrackToAac(inFile, audioTrackIdx)
                }.getOrNull()
            } else {
                null
            }

            muxer = MediaMuxer(outFile.absolutePath, MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4)
            val muxVideoTrack = muxer.addTrack(videoFmt)
            var muxAudioTrack = -1
            if (encodedAacPackets != null && encodedAacPackets.samples.isNotEmpty()) {
                muxAudioTrack = muxer.addTrack(encodedAacPackets.outputFormat)
            }

            muxer.start()
            muxerStarted = true

            // 1. Copy video stream bit-exact
            extractor.selectTrack(videoTrackIdx)
            val buf = ByteBuffer.allocate(maxOf(2 * 1024 * 1024, trackMaxInput))
            val info = MediaCodec.BufferInfo()
            while (true) {
                val sampleSize = extractor.readSampleData(buf, 0)
                if (sampleSize < 0) break
                info.offset = 0
                info.size = sampleSize
                info.presentationTimeUs = extractor.sampleTime
                @Suppress("WrongConstant")
                info.flags = extractor.sampleFlags
                muxer.writeSampleData(muxVideoTrack, buf, info)
                extractor.advance()
            }

            // 2. Write AAC audio samples if available
            if (muxAudioTrack != -1 && encodedAacPackets != null) {
                for (pkt in encodedAacPackets.samples) {
                    muxer.writeSampleData(muxAudioTrack, ByteBuffer.wrap(pkt.data), pkt.info)
                }
            }
        } finally {
            if (muxerStarted) {
                runCatching { muxer?.stop() }
            }
            runCatching { muxer?.release() }
            runCatching { extractor.release() }
        }
    }

    private data class EncodedSample(val data: ByteArray, val info: MediaCodec.BufferInfo)
    private data class EncodedAudioResult(val outputFormat: MediaFormat, val samples: List<EncodedSample>)

    private fun encodeAudioTrackToAac(inFile: File, audioTrackIdx: Int): EncodedAudioResult {
        val extractor = MediaExtractor()
        extractor.setDataSource(inFile.absolutePath)
        extractor.selectTrack(audioTrackIdx)
        val inFmt = extractor.getTrackFormat(audioTrackIdx)
        val inMime = inFmt.getString(MediaFormat.KEY_MIME).orEmpty()

        val sampleRate = if (inFmt.containsKey(MediaFormat.KEY_SAMPLE_RATE)) {
            inFmt.getInteger(MediaFormat.KEY_SAMPLE_RATE)
        } else {
            44100
        }
        val channelCount = if (inFmt.containsKey(MediaFormat.KEY_CHANNEL_COUNT)) {
            inFmt.getInteger(MediaFormat.KEY_CHANNEL_COUNT)
        } else {
            1
        }

        val isRawPcm = inMime == MediaFormat.MIMETYPE_AUDIO_RAW
        val decoder = if (!isRawPcm) {
            MediaCodec.createDecoderByType(inMime).apply {
                configure(inFmt, null, null, 0)
                start()
            }
        } else {
            null
        }

        val aacFormat = MediaFormat.createAudioFormat(
            MediaFormat.MIMETYPE_AUDIO_AAC,
            sampleRate,
            channelCount
        ).apply {
            setInteger(MediaFormat.KEY_AAC_PROFILE, MediaCodecInfo.CodecProfileLevel.AACObjectLC)
            setInteger(MediaFormat.KEY_BIT_RATE, 128_000)
            setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, 256 * 1024)
        }
        val encoder = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_AUDIO_AAC).apply {
            configure(aacFormat, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
            start()
        }

        val samples = mutableListOf<EncodedSample>()
        var outputFormat = aacFormat
        val encInfo = MediaCodec.BufferInfo()
        val decInfo = MediaCodec.BufferInfo()
        var extractorDone = false
        var encoderInputDone = false
        var encoderOutputDone = false

        var pendingPcmBytes: ByteArray? = null
        var pendingPcmOffset = 0
        var pendingPtsUs = 0L
        var pendingEos = false
        var noProgressIterations = 0

        try {
            while (!encoderOutputDone) {
                var madeProgress = false

                if (decoder == null) {
                    // Feed raw PCM directly from MediaExtractor into AAC MediaCodec encoder
                    if (!encoderInputDone) {
                        val inIdx = encoder.dequeueInputBuffer(10_000)
                        if (inIdx >= 0) {
                            val inBuf = encoder.getInputBuffer(inIdx)!!
                            val sz = extractor.readSampleData(inBuf, 0)
                            if (sz < 0) {
                                encoder.queueInputBuffer(
                                    inIdx, 0, 0, 0, MediaCodec.BUFFER_FLAG_END_OF_STREAM
                                )
                                encoderInputDone = true
                            } else {
                                encoder.queueInputBuffer(inIdx, 0, sz, extractor.sampleTime, 0)
                                extractor.advance()
                            }
                            madeProgress = true
                        }
                    }
                } else {
                    if (!extractorDone) {
                        val decInIdx = decoder.dequeueInputBuffer(5_000)
                        if (decInIdx >= 0) {
                            val buf = decoder.getInputBuffer(decInIdx)!!
                            val sz = extractor.readSampleData(buf, 0)
                            if (sz < 0) {
                                decoder.queueInputBuffer(
                                    decInIdx, 0, 0, 0, MediaCodec.BUFFER_FLAG_END_OF_STREAM
                                )
                                extractorDone = true
                            } else {
                                decoder.queueInputBuffer(decInIdx, 0, sz, extractor.sampleTime, 0)
                                extractor.advance()
                            }
                            madeProgress = true
                        }
                    }

                    if (pendingPcmBytes == null && !pendingEos) {
                        val decOutIdx = decoder.dequeueOutputBuffer(decInfo, 5_000)
                        if (decOutIdx >= 0) {
                            val decBuf = decoder.getOutputBuffer(decOutIdx)!!
                            val bytes = if (decInfo.size > 0) {
                                ByteArray(decInfo.size).also {
                                    decBuf.position(decInfo.offset)
                                    decBuf.get(it)
                                }
                            } else {
                                ByteArray(0)
                            }
                            pendingPcmBytes = bytes
                            pendingPcmOffset = 0
                            pendingPtsUs = decInfo.presentationTimeUs
                            pendingEos = (decInfo.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0
                            decoder.releaseOutputBuffer(decOutIdx, false)
                            madeProgress = true
                        }
                    }

                    val buffered = pendingPcmBytes
                    if (!encoderInputDone && (buffered != null || pendingEos)) {
                        val encInIdx = encoder.dequeueInputBuffer(10_000)
                        if (encInIdx >= 0) {
                            val encBuf = encoder.getInputBuffer(encInIdx)!!
                            encBuf.clear()
                            val totalBytes = buffered?.size ?: 0
                            val remaining = totalBytes - pendingPcmOffset
                            val chunkSize = minOf(remaining, encBuf.remaining())
                            if (buffered != null && chunkSize > 0) {
                                encBuf.put(buffered, pendingPcmOffset, chunkSize)
                            }
                            pendingPcmOffset += chunkSize
                            val finishedBuffer = pendingPcmOffset >= totalBytes
                            val isEosNow = finishedBuffer && pendingEos
                            encoder.queueInputBuffer(
                                encInIdx,
                                0,
                                chunkSize,
                                pendingPtsUs,
                                if (isEosNow) MediaCodec.BUFFER_FLAG_END_OF_STREAM else 0
                            )
                            if (finishedBuffer) {
                                pendingPcmBytes = null
                                pendingPcmOffset = 0
                                if (isEosNow) {
                                    encoderInputDone = true
                                }
                            }
                            madeProgress = true
                        }
                    }
                }

                val encOutIdx = encoder.dequeueOutputBuffer(encInfo, 10_000)
                when {
                    encOutIdx == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED -> {
                        outputFormat = encoder.outputFormat
                        madeProgress = true
                    }
                    encOutIdx >= 0 -> {
                        val outBuf = encoder.getOutputBuffer(encOutIdx)!!
                        if (encInfo.size > 0 && (encInfo.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG) == 0) {
                            val data = ByteArray(encInfo.size)
                            outBuf.position(encInfo.offset)
                            outBuf.get(data)
                            val copyInfo = MediaCodec.BufferInfo().apply {
                                set(0, data.size, encInfo.presentationTimeUs, encInfo.flags)
                            }
                            samples.add(EncodedSample(data, copyInfo))
                        }
                        if ((encInfo.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) {
                            encoderOutputDone = true
                        }
                        encoder.releaseOutputBuffer(encOutIdx, false)
                        madeProgress = true
                    }
                }

                noProgressIterations = if (madeProgress) 0 else noProgressIterations + 1
                if (noProgressIterations >= 2000) {
                    throw FfiException.Message("Audio transcoding timed out")
                }
            }
        } finally {
            runCatching { decoder?.stop() }
            runCatching { decoder?.release() }
            runCatching { encoder.stop() }
            runCatching { encoder.release() }
            runCatching { extractor.release() }
        }

        return EncodedAudioResult(outputFormat, samples)
    }
}
