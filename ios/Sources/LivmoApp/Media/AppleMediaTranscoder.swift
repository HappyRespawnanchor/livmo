import AVFoundation
import Foundation
import ImageIO
#if canImport(LivmoFFI)
import LivmoFFI
#endif
import UniformTypeIdentifiers

/// Native Apple transcoder for livmo-core selective compatibility mode:
/// - HEIC/HEIF -> JPEG via ImageIO (preserves orientation & metadata, quality 0.95)
/// - Incompatible MP4 audio (e.g. LPCM) -> AAC via AVFoundation while copying video bit-exact.
final class AppleMediaTranscoder: FfiTranscoder, @unchecked Sendable {

    func heicToJpeg(heicPath: String) throws -> Data {
        let url = URL(fileURLWithPath: heicPath)
        guard let source = CGImageSourceCreateWithURL(url as CFURL, nil) else {
            throw FfiError.Message(message: "Failed to open HEIC image at \(heicPath)")
        }
        guard let destData = CFDataCreateMutable(kCFAllocatorDefault, 0),
              let destination = CGImageDestinationCreateWithData(
                  destData,
                  UTType.jpeg.identifier as CFString,
                  1,
                  nil
              )
        else {
            throw FfiError.Message(message: "Failed to create JPEG encoder destination")
        }

        var options: [CFString: Any] = [
            kCGImageDestinationLossyCompressionQuality: 0.95,
        ]
        if #available(iOS 18.0, *) {
            options[kCGImageDestinationPreserveGainMap] = true
        }
        CGImageDestinationAddImageFromSource(destination, source, 0, options as CFDictionary)
        guard CGImageDestinationFinalize(destination) else {
            throw FfiError.Message(message: "ImageIO failed to encode JPEG from HEIC")
        }
        return destData as Data
    }

    func transcodeAudioToAac(mp4Bytes: Data) throws -> Data {
        let tempDir = FileManager.default.temporaryDirectory
        let token = UUID().uuidString
        let inURL = tempDir.appendingPathComponent("livmo_in_\(token).mp4")
        let outURL = tempDir.appendingPathComponent("livmo_out_\(token).mp4")
        defer {
            try? FileManager.default.removeItem(at: inURL)
            try? FileManager.default.removeItem(at: outURL)
        }

        try mp4Bytes.write(to: inURL, options: .atomic)
        try remuxVideoBitExactWithAacAudio(inputURL: inURL, outputURL: outURL)
        return try Data(contentsOf: outURL)
    }

    private func remuxVideoBitExactWithAacAudio(inputURL: URL, outputURL: URL) throws {
        let asset = AVURLAsset(url: inputURL)

        let (videoTracks, audioTracks) = try loadTracksSynchronously(asset: asset)
        guard let videoTrack = videoTracks.first else {
            throw FfiError.Message(message: "No video track found in container")
        }

        let reader = try AVAssetReader(asset: asset)
        let writer = try AVAssetWriter(outputURL: outputURL, fileType: .mp4)

        // Video pass-through: nil outputSettings guarantees bit-exact copy of H.264/HEVC samples.
        let videoOutput = AVAssetReaderTrackOutput(track: videoTrack, outputSettings: nil)
        videoOutput.alwaysCopiesSampleData = false
        guard reader.canAdd(videoOutput) else {
            throw FfiError.Message(message: "Cannot attach video reader output")
        }
        reader.add(videoOutput)

        let videoHint = try loadFormatDescriptionSynchronously(track: videoTrack)
        let videoInput = AVAssetWriterInput(mediaType: .video, outputSettings: nil, sourceFormatHint: videoHint)
        videoInput.expectsMediaDataInRealTime = false
        videoInput.transform = try loadPreferredTransformSynchronously(track: videoTrack)
        guard writer.canAdd(videoInput) else {
            throw FfiError.Message(message: "Cannot attach video writer input")
        }
        writer.add(videoInput)

        var audioOutput: AVAssetReaderTrackOutput?
        var audioInput: AVAssetWriterInput?

        if let audioTrack = audioTracks.first {
            let pcmSettings: [String: Any] = [
                AVFormatIDKey: kAudioFormatLinearPCM,
                AVLinearPCMBitDepthKey: 16,
                AVLinearPCMIsFloatKey: false,
                AVLinearPCMIsBigEndianKey: false,
                AVLinearPCMIsNonInterleaved: false,
            ]
            let aOut = AVAssetReaderTrackOutput(track: audioTrack, outputSettings: pcmSettings)
            aOut.alwaysCopiesSampleData = false
            if reader.canAdd(aOut) {
                let (sampleRate, channels) = resolveAudioParams(track: audioTrack)
                let aacSettings: [String: Any] = [
                    AVFormatIDKey: kAudioFormatMPEG4AAC,
                    AVSampleRateKey: sampleRate,
                    AVNumberOfChannelsKey: channels,
                    AVEncoderBitRateKey: 128_000,
                ]
                let aIn = AVAssetWriterInput(mediaType: .audio, outputSettings: aacSettings)
                aIn.expectsMediaDataInRealTime = false
                if writer.canAdd(aIn) {
                    reader.add(aOut)
                    writer.add(aIn)
                    audioOutput = aOut
                    audioInput = aIn
                }
            }
        }

        guard writer.startWriting() else {
            throw FfiError.Message(message: writer.error?.localizedDescription ?? "Failed to start AVAssetWriter")
        }
        guard reader.startReading() else {
            writer.cancelWriting()
            throw FfiError.Message(message: reader.error?.localizedDescription ?? "Failed to start AVAssetReader")
        }

        writer.startSession(atSourceTime: .zero)

        let pumpGroup = DispatchGroup()
        pumpGroup.enter()
        let videoQueue = DispatchQueue(label: "com.livmo.transcode.video")
        var videoFinished = false
        videoInput.requestMediaDataWhenReady(on: videoQueue) {
            if videoFinished { return }
            while videoInput.isReadyForMoreMediaData {
                if let sample = videoOutput.copyNextSampleBuffer() {
                    if !videoInput.append(sample) {
                        videoFinished = true
                        videoInput.markAsFinished()
                        pumpGroup.leave()
                        return
                    }
                } else {
                    videoFinished = true
                    videoInput.markAsFinished()
                    pumpGroup.leave()
                    return
                }
            }
        }

        if let aOut = audioOutput, let aIn = audioInput {
            pumpGroup.enter()
            let audioQueue = DispatchQueue(label: "com.livmo.transcode.audio")
            var audioFinished = false
            aIn.requestMediaDataWhenReady(on: audioQueue) {
                if audioFinished { return }
                while aIn.isReadyForMoreMediaData {
                    if let sample = aOut.copyNextSampleBuffer() {
                        if !aIn.append(sample) {
                            audioFinished = true
                            aIn.markAsFinished()
                            pumpGroup.leave()
                            return
                        }
                    } else {
                        audioFinished = true
                        aIn.markAsFinished()
                        pumpGroup.leave()
                        return
                    }
                }
            }
        }

        pumpGroup.wait()

        if reader.status == .failed {
            writer.cancelWriting()
            throw FfiError.Message(message: reader.error?.localizedDescription ?? "AVAssetReader failed")
        }

        let finishSem = DispatchSemaphore(value: 0)
        writer.finishWriting {
            finishSem.signal()
        }
        finishSem.wait()

        if writer.status != .completed {
            throw FfiError.Message(message: writer.error?.localizedDescription ?? "AVAssetWriter failed")
        }
    }

    private func loadTracksSynchronously(asset: AVAsset) throws -> ([AVAssetTrack], [AVAssetTrack]) {
        let sem = DispatchSemaphore(value: 0)
        var result: Result<([AVAssetTrack], [AVAssetTrack]), Error>?
        Task.detached(priority: .userInitiated) {
            do {
                let v = try await asset.loadTracks(withMediaType: .video)
                let a = try await asset.loadTracks(withMediaType: .audio)
                result = .success((v, a))
            } catch {
                result = .failure(error)
            }
            sem.signal()
        }
        sem.wait()
        return try result!.get()
    }

    private func loadFormatDescriptionSynchronously(track: AVAssetTrack) throws -> CMFormatDescription? {
        let sem = DispatchSemaphore(value: 0)
        var result: Result<[CMFormatDescription], Error>?
        Task.detached {
            do {
                let descs = try await track.load(.formatDescriptions)
                result = .success(descs)
            } catch {
                result = .failure(error)
            }
            sem.signal()
        }
        sem.wait()
        return try result!.get().first
    }

    private func loadPreferredTransformSynchronously(track: AVAssetTrack) throws -> CGAffineTransform {
        let sem = DispatchSemaphore(value: 0)
        var result: Result<CGAffineTransform, Error>?
        Task.detached {
            do {
                let t = try await track.load(.preferredTransform)
                result = .success(t)
            } catch {
                result = .failure(error)
            }
            sem.signal()
        }
        sem.wait()
        return try result!.get()
    }

    private func resolveAudioParams(track: AVAssetTrack) -> (Double, Int) {
        guard let desc = try? loadFormatDescriptionSynchronously(track: track),
              let asbd = CMAudioFormatDescriptionGetStreamBasicDescription(desc)?.pointee
        else {
            return (44_100, 1)
        }
        let sr = asbd.mSampleRate > 0 ? asbd.mSampleRate : 44_100
        let ch = asbd.mChannelsPerFrame > 0 ? min(Int(asbd.mChannelsPerFrame), 2) : 1
        return (sr, ch)
    }
}
