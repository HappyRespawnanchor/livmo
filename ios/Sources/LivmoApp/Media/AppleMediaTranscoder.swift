import AVFoundation
import CoreMedia
import Foundation
import ImageIO
#if canImport(LivmoFFI)
import LivmoFFI
#endif
import UniformTypeIdentifiers

/// Native Apple transcoder and PhotoKit compatibility helpers:
/// - HEIC/HEIF -> JPEG via ImageIO (preserves orientation, EXIF, and Ultra HDR GainMap on iOS 18+)
/// - Incompatible MP4 audio (e.g. LPCM / AMR / Opus) -> AAC via AVFoundation while copying video bit-exact
/// - Native ImageIO `{MakerApple}` verification/injection + native `AVAssetWriter(.mov)` remux fallback
///   to prevent `PHPhotosErrorDomain` error 3302 across iOS 15–26.
final class AppleMediaTranscoder: FfiTranscoder, @unchecked Sendable {

    private let lossLock = NSLock()
    private var _gainMapLossCount = 0

    func resetGainMapLossCount() {
        lossLock.lock()
        _gainMapLossCount = 0
        lossLock.unlock()
    }

    func consumeGainMapLossCount() -> Int {
        lossLock.lock()
        let count = _gainMapLossCount
        _gainMapLossCount = 0
        lossLock.unlock()
        return count
    }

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
        } else if CGImageSourceCopyAuxiliaryDataInfoAtIndex(
            source,
            0,
            kCGImageAuxiliaryDataTypeHDRGainMap
        ) != nil {
            lossLock.lock()
            _gainMapLossCount += 1
            lossLock.unlock()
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
        try Self.remuxContainer(
            inputURL: inURL,
            outputURL: outURL,
            fileType: .mp4,
            liveAssetId: nil,
            stillImageTimeUs: nil
        )
        return try Data(contentsOf: outURL)
    }

    /// Remux an MP4 preview clip into a native QuickTime `.mov` with standard Apple AAC-LC audio
    /// (video stream copied bit-exact) so iOS 15 `AVPlayer` plays audio reliably for Android Motion Photos.
    static func remuxPreviewMov(inputURL: URL, outputURL: URL) throws {
        try remuxContainer(
            inputURL: inputURL,
            outputURL: outputURL,
            fileType: .mov,
            liveAssetId: nil,
            stillImageTimeUs: nil
        )
    }

    /// Check whether ImageIO natively recognizes `{MakerApple}[17] == assetId` on `sourceURL`;
    /// if not (or if `preferHeic` is requested for iOS 15+ PhotoKit fallback), re-emit via ImageIO
    /// with canonical `kCGImagePropertyMakerAppleDictionary` metadata.
    static func ensureLivePhotoStillImage(
        sourceURL: URL,
        workingDir: URL,
        stem: String,
        assetId: String,
        preferHeic: Bool
    ) throws -> URL {
        guard let source = CGImageSourceCreateWithURL(sourceURL as CFURL, nil) else {
            throw NSError(
                domain: "LivmoPhotos",
                code: 3302,
                userInfo: [NSLocalizedDescriptionKey: "Unable to read converted Live Photo image"]
            )
        }

        let existingProps = (CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [String: Any]) ?? [:]
        if !preferHeic,
           let makerApple = existingProps[kCGImagePropertyMakerAppleDictionary as String] as? [String: Any],
           let foundId = makerApple["17"] as? String,
           foundId.caseInsensitiveCompare(assetId) == .orderedSame
        {
            let ext = sourceURL.pathExtension.isEmpty ? "JPG" : sourceURL.pathExtension.uppercased()
            let stagedURL = workingDir.appendingPathComponent("\(stem).\(ext)")
            if stagedURL != sourceURL {
                try? FileManager.default.removeItem(at: stagedURL)
                try FileManager.default.copyItem(at: sourceURL, to: stagedURL)
            }
            return stagedURL
        }

        var props = existingProps
        var makerApple = (props[kCGImagePropertyMakerAppleDictionary as String] as? [String: Any]) ?? [:]
        makerApple["17"] = assetId
        props[kCGImagePropertyMakerAppleDictionary as String] = makerApple

        if let orient = props[kCGImagePropertyOrientation as String] as? Int, !(1...8).contains(orient) {
            props[kCGImagePropertyOrientation as String] = 1
        }
        if var tiff = props[kCGImagePropertyTIFFDictionary as String] as? [String: Any],
           let tiffOrient = tiff[kCGImagePropertyTIFFOrientation as String] as? Int,
           !(1...8).contains(tiffOrient)
        {
            tiff[kCGImagePropertyTIFFOrientation as String] = 1
            props[kCGImagePropertyTIFFDictionary as String] = tiff
        }

        props[kCGImageDestinationLossyCompressionQuality as String] = 0.95
        if #available(iOS 18.0, *) {
            props[kCGImageDestinationPreserveGainMap as String] = true
        }

        let supportedDestTypes = (CGImageDestinationCopyTypeIdentifiers() as? [String]) ?? []
        let useHeic = preferHeic && supportedDestTypes.contains(UTType.heic.identifier)
        let targetUTI = (useHeic ? UTType.heic.identifier : UTType.jpeg.identifier) as CFString
        let targetExt = useHeic ? "HEIC" : "JPG"
        let outURL = workingDir.appendingPathComponent("\(stem).\(targetExt)")
        try? FileManager.default.removeItem(at: outURL)

        guard let destination = CGImageDestinationCreateWithURL(outURL as CFURL, targetUTI, 1, nil) else {
            throw NSError(
                domain: "LivmoPhotos",
                code: 3302,
                userInfo: [NSLocalizedDescriptionKey: "Failed to initialize ImageIO Live Photo encoder"]
            )
        }
        CGImageDestinationAddImageFromSource(destination, source, 0, props as CFDictionary)
        guard CGImageDestinationFinalize(destination) else {
            throw NSError(
                domain: "LivmoPhotos",
                code: 3302,
                userInfo: [NSLocalizedDescriptionKey: "Failed to finalize Live Photo image metadata"]
            )
        }
        return outURL
    }

    /// Remux a video container into a canonical Apple Live Photo QuickTime `.mov` via `AVAssetWriter`
    /// while copying H.264/HEVC video samples bit-exact (`outputSettings: nil`).
    static func remuxLivePhotoMovNatively(
        inputURL: URL,
        outputURL: URL,
        assetId: String,
        stillImageTimeUs: Int64,
        transcodeAudio: Bool = true
    ) throws {
        try? FileManager.default.removeItem(at: outputURL)
        try remuxContainer(
            inputURL: inputURL,
            outputURL: outputURL,
            fileType: .mov,
            liveAssetId: assetId,
            stillImageTimeUs: stillImageTimeUs,
            transcodeAudio: transcodeAudio
        )
    }

    private static func remuxContainer(
        inputURL: URL,
        outputURL: URL,
        fileType: AVFileType,
        liveAssetId: String?,
        stillImageTimeUs: Int64?,
        transcodeAudio: Bool = true
    ) throws {
        let asset = AVURLAsset(url: inputURL)

        let (videoTracks, audioTracks) = try loadTracksSynchronously(asset: asset)
        guard let videoTrack = videoTracks.first else {
            throw FfiError.Message(message: "No playable video track found in container")
        }

        let reader = try AVAssetReader(asset: asset)
        let writer = try AVAssetWriter(outputURL: outputURL, fileType: fileType)

        if let liveAssetId {
            let idItem = AVMutableMetadataItem()
            idItem.keySpace = .quickTimeMetadata
            idItem.key = "com.apple.quicktime.content.identifier" as (NSCopying & NSObjectProtocol)
            idItem.dataType = kCMMetadataBaseDataType_UTF8 as String
            idItem.value = liveAssetId as (NSCopying & NSObjectProtocol)
            writer.metadata = [idItem]
        }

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
        videoInput.transform = (try? loadPreferredTransformSynchronously(track: videoTrack)) ?? .identity
        guard writer.canAdd(videoInput) else {
            throw FfiError.Message(message: "Cannot attach video writer input")
        }
        writer.add(videoInput)

        var audioOutput: AVAssetReaderTrackOutput?
        var audioInput: AVAssetWriterInput?

        if let audioTrack = audioTracks.first {
            if !transcodeAudio {
                let aOut = AVAssetReaderTrackOutput(track: audioTrack, outputSettings: nil)
                aOut.alwaysCopiesSampleData = false
                let audioHint = try? loadFormatDescriptionSynchronously(track: audioTrack)
                let aIn = AVAssetWriterInput(mediaType: .audio, outputSettings: nil, sourceFormatHint: audioHint)
                aIn.expectsMediaDataInRealTime = false
                if reader.canAdd(aOut), writer.canAdd(aIn) {
                    reader.add(aOut)
                    writer.add(aIn)
                    audioOutput = aOut
                    audioInput = aIn
                }
            }
            if audioOutput == nil {
                let (_, channels) = resolveAudioParams(track: audioTrack)
                let targetSampleRate: Double = 44_100
                let pcmSettings: [String: Any] = [
                    AVFormatIDKey: kAudioFormatLinearPCM,
                    AVSampleRateKey: targetSampleRate,
                    AVNumberOfChannelsKey: channels,
                    AVLinearPCMBitDepthKey: 16,
                    AVLinearPCMIsFloatKey: false,
                    AVLinearPCMIsBigEndianKey: false,
                    AVLinearPCMIsNonInterleaved: false,
                ]
                let aOut = AVAssetReaderTrackOutput(track: audioTrack, outputSettings: pcmSettings)
                aOut.alwaysCopiesSampleData = false
                if reader.canAdd(aOut) {
                    let aacSettings: [String: Any] = [
                        AVFormatIDKey: kAudioFormatMPEG4AAC,
                        AVSampleRateKey: targetSampleRate,
                        AVNumberOfChannelsKey: channels,
                        AVEncoderBitRateKey: channels == 1 ? 64_000 : 128_000,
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
        }

        var stillMetaAdaptor: AVAssetWriterInputMetadataAdaptor?
        var stillMetaInput: AVAssetWriterInput?
        if liveAssetId != nil {
            let spec: [String: Any] = [
                kCMMetadataFormatDescriptionMetadataSpecificationKey_Identifier as String:
                    "mdta/com.apple.quicktime.still-image-time",
                kCMMetadataFormatDescriptionMetadataSpecificationKey_DataType as String:
                    kCMMetadataBaseDataType_SInt8 as String,
            ]
            var descOut: CMFormatDescription?
            let status = CMMetadataFormatDescriptionCreateWithMetadataSpecifications(
                allocator: kCFAllocatorDefault,
                metadataType: kCMMetadataFormatType_Boxed,
                metadataSpecifications: [spec] as CFArray,
                formatDescriptionOut: &descOut
            )
            if status == noErr, let metaDesc = descOut {
                let mIn = AVAssetWriterInput(mediaType: .metadata, outputSettings: nil, sourceFormatHint: metaDesc)
                mIn.expectsMediaDataInRealTime = false
                if writer.canAdd(mIn) {
                    let adaptor = AVAssetWriterInputMetadataAdaptor(assetWriterInput: mIn)
                    writer.add(mIn)
                    stillMetaInput = mIn
                    stillMetaAdaptor = adaptor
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

        if let adaptor = stillMetaAdaptor, let mIn = stillMetaInput {
            let item = AVMutableMetadataItem()
            item.keySpace = .quickTimeMetadata
            item.key = "com.apple.quicktime.still-image-time" as (NSCopying & NSObjectProtocol)
            item.dataType = kCMMetadataBaseDataType_SInt8 as String
            item.value = NSNumber(value: Int8(0))
            let pts = CMTime(value: max(0, stillImageTimeUs ?? 0), timescale: 1_000_000)
            let dur = CMTime(value: 1, timescale: 30)
            let group = AVTimedMetadataGroup(items: [item], timeRange: CMTimeRange(start: pts, duration: dur))
            _ = adaptor.append(group)
            mIn.markAsFinished()
        }

        let pumpGroup = DispatchGroup()
        let pumpQueue = DispatchQueue(label: "com.livmo.transcode.pump")
        var videoFinished = false
        var audioFinished = (audioOutput == nil || audioInput == nil)

        func finishVideo() {
            guard !videoFinished else { return }
            videoFinished = true
            videoInput.markAsFinished()
            pumpGroup.leave()
        }

        func finishAudio() {
            guard !audioFinished else { return }
            audioFinished = true
            audioInput?.markAsFinished()
            pumpGroup.leave()
        }

        func abortRemaining() {
            finishVideo()
            finishAudio()
        }

        pumpGroup.enter()
        if audioOutput != nil && audioInput != nil {
            pumpGroup.enter()
        }

        pumpQueue.sync {
            videoInput.requestMediaDataWhenReady(on: pumpQueue) {
                if videoFinished { return }
                if writer.status != .writing {
                    abortRemaining()
                    return
                }
                while videoInput.isReadyForMoreMediaData {
                    if writer.status != .writing {
                        abortRemaining()
                        return
                    }
                    if let sample = videoOutput.copyNextSampleBuffer() {
                        if !videoInput.append(sample) {
                            abortRemaining()
                            return
                        }
                    } else {
                        finishVideo()
                        return
                    }
                }
            }

            if let aOut = audioOutput, let aIn = audioInput {
                aIn.requestMediaDataWhenReady(on: pumpQueue) {
                    if audioFinished { return }
                    if writer.status != .writing {
                        abortRemaining()
                        return
                    }
                    while aIn.isReadyForMoreMediaData {
                        if writer.status != .writing {
                            abortRemaining()
                            return
                        }
                        if let sample = aOut.copyNextSampleBuffer() {
                            if !aIn.append(sample) {
                                abortRemaining()
                                return
                            }
                        } else {
                            finishAudio()
                            return
                        }
                    }
                }
            }
        }

        pumpGroup.wait()

        if reader.status == .failed {
            writer.cancelWriting()
            throw FfiError.Message(message: reader.error?.localizedDescription ?? "AVAssetReader failed")
        }

        if writer.status != .writing {
            let errMsg = writer.error?.localizedDescription ?? "AVAssetWriter failed before finishing"
            writer.cancelWriting()
            throw FfiError.Message(message: errMsg)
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

    private static func loadTracksSynchronously(asset: AVAsset) throws -> ([AVAssetTrack], [AVAssetTrack]) {
        // Use AVFoundation's GCD-backed loadValuesAsynchronously instead of Task.detached so
        // waiting on a semaphore never blocks or deadlocks Swift Concurrency's cooperative pool.
        let sem = DispatchSemaphore(value: 0)
        asset.loadValuesAsynchronously(forKeys: ["tracks"]) {
            sem.signal()
        }
        sem.wait()

        var loadError: NSError?
        let status = asset.statusOfValue(forKey: "tracks", error: &loadError)
        if status == .failed {
            throw loadError ?? FfiError.Message(message: "Failed to load AVAsset tracks")
        }
        let v = asset.tracks(withMediaType: .video)
        let a = asset.tracks(withMediaType: .audio)
        return (v, a)
    }

    private static func loadFormatDescriptionSynchronously(track: AVAssetTrack) throws -> CMFormatDescription? {
        for desc in track.formatDescriptions {
            if CFGetTypeID(desc as CFTypeRef) == CMFormatDescriptionGetTypeID() {
                return (desc as! CMFormatDescription)
            }
        }
        return nil
    }

    private static func loadPreferredTransformSynchronously(track: AVAssetTrack) throws -> CGAffineTransform {
        return track.preferredTransform
    }

    private static func resolveAudioParams(track: AVAssetTrack) -> (Double, Int) {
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
