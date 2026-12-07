import XCTest
#if canImport(LivmoApp)
@testable import LivmoApp
import LivmoFFI
#else
@testable import Livmo
#endif

final class MediaTaskItemTests: XCTestCase {
    func testLegacyVivoMp4PairIsConvertibleToAllTargets() {
        let item = MediaTaskItem(
            id: "1",
            assetIdentifier: nil,
            inputURL: URL(fileURLWithPath: "/tmp/IMG_001.jpg"),
            displayName: "IMG_001.jpg",
            kind: .stillImage,
            imageFormat: "jpeg",
            motionVersion: nil,
            fileSize: 1024,
            assetId: nil,
            videoOffset: nil,
            videoLength: nil,
            presentationTimestampUs: nil,
            pairedVideoURL: URL(fileURLWithPath: "/tmp/IMG_001.mp4")
        )

        XCTAssertTrue(item.isVivoLivePair)
        XCTAssertTrue(item.isVivoLive)
        XCTAssertFalse(item.isLivePhoto)
        XCTAssertTrue(item.isConvertible)
        XCTAssertFalse(item.alreadyMatchesTarget(.livePhoto))
        XCTAssertFalse(item.alreadyMatchesTarget(.motionPhoto))
        XCTAssertFalse(item.alreadyMatchesTarget(.huaweiLive))
        XCTAssertFalse(item.alreadyMatchesTarget(.vivoLive))
    }

    func testNewSingleFileVivoMatchesOnlyVivoTarget() {
        let item = MediaTaskItem(
            id: "2",
            assetIdentifier: nil,
            inputURL: URL(fileURLWithPath: "/tmp/IMG_002.jpg"),
            displayName: "IMG_002.jpg",
            kind: .motionPhoto,
            imageFormat: "jpeg",
            motionVersion: "vivo_live",
            fileSize: 2048,
            assetId: nil,
            videoOffset: 1024,
            videoLength: 1024,
            presentationTimestampUs: 500_000,
            pairedVideoURL: nil
        )

        XCTAssertFalse(item.isVivoLivePair)
        XCTAssertTrue(item.isVivoLive)
        XCTAssertTrue(item.alreadyMatchesTarget(.vivoLive))
        XCTAssertFalse(item.alreadyMatchesTarget(.motionPhoto))
        XCTAssertFalse(item.alreadyMatchesTarget(.huaweiLive))
        XCTAssertFalse(item.alreadyMatchesTarget(.livePhoto))
    }

    func testAppleLivePhotoMatchesOnlyLivePhotoTarget() {
        let item = MediaTaskItem(
            id: "3",
            assetIdentifier: nil,
            inputURL: URL(fileURLWithPath: "/tmp/IMG_003.heic"),
            displayName: "IMG_003.heic",
            kind: .livePhotoImage,
            imageFormat: "heic",
            motionVersion: nil,
            fileSize: 1024,
            assetId: "ABC",
            videoOffset: nil,
            videoLength: nil,
            presentationTimestampUs: nil,
            pairedVideoURL: URL(fileURLWithPath: "/tmp/IMG_003.mov")
        )

        XCTAssertTrue(item.isLivePhoto)
        XCTAssertFalse(item.isVivoLivePair)
        XCTAssertTrue(item.alreadyMatchesTarget(.livePhoto))
        XCTAssertFalse(item.alreadyMatchesTarget(.vivoLive))
    }

    @MainActor
    func testSmartAutoTargetOnIOS() {
        let apple = MediaTaskItem(
            id: "a",
            assetIdentifier: "asset-a",
            inputURL: nil,
            displayName: "a.heic",
            kind: .livePhotoImage,
            imageFormat: "heic",
            motionVersion: nil,
            fileSize: 1024,
            assetId: nil,
            videoOffset: nil,
            videoLength: nil,
            presentationTimestampUs: nil,
            pairedVideoURL: nil
        )
        let google = MediaTaskItem(
            id: "g",
            assetIdentifier: nil,
            inputURL: URL(fileURLWithPath: "/tmp/g.jpg"),
            displayName: "g.jpg",
            kind: .motionPhoto,
            imageFormat: "jpeg",
            motionVersion: "v1",
            fileSize: 1024,
            assetId: nil,
            videoOffset: 512,
            videoLength: 512,
            presentationTimestampUs: 0,
            pairedVideoURL: nil
        )
        let legacyVivo = MediaTaskItem(
            id: "vl",
            assetIdentifier: nil,
            inputURL: URL(fileURLWithPath: "/tmp/vl.jpg"),
            displayName: "vl.jpg",
            kind: .stillImage,
            imageFormat: "jpeg",
            motionVersion: "vivo_live",
            fileSize: 1024,
            assetId: nil,
            videoOffset: nil,
            videoLength: nil,
            presentationTimestampUs: nil,
            pairedVideoURL: URL(fileURLWithPath: "/tmp/vl.mp4")
        )

        XCTAssertEqual(LivmoStore.resolveTargetFormat(.auto, for: apple), .motionPhoto)
        XCTAssertEqual(LivmoStore.resolveTargetFormat(.auto, for: google), .livePhoto)
        XCTAssertEqual(LivmoStore.resolveTargetFormat(.auto, for: legacyVivo), .livePhoto)
    }

    func testExtractLegacyVivoPairingId() {
        let legacy = Data(#"{"com.android.camera.livephoto":"179654396250095440d400000000"}"#.utf8)
        XCTAssertEqual(LivmoStore.extractVivoLivePhotoId(from: legacy), "179654396250095440d400000000")

        let newVivo = Data(#"{"com.android.camera.livephoto":"motionphoto00010000000000000"}"#.utf8)
        XCTAssertNil(LivmoStore.extractVivoLivePhotoId(from: newVivo))
    }
}
