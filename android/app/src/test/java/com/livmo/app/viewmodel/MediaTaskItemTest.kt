package com.livmo.app.viewmodel

import com.livmo.app.data.TargetFormat
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.livmo_ffi.FfiInspectReport
import uniffi.livmo_ffi.FfiMediaKind

class MediaTaskItemTest {

    private fun report(
        kind: FfiMediaKind,
        imageFormat: String? = "jpeg",
        motionVersion: String? = null,
        assetId: String? = null,
    ) = FfiInspectReport(
        path = "/tmp/sample.jpg",
        kind = kind,
        imageFormat = imageFormat,
        motionVersion = motionVersion,
        assetId = assetId,
        videoOffset = null,
        videoLength = null,
        presentationTimestampUs = null,
        hasStillImageTime = false,
        fileSize = 1024u,
    )

    @Test
    fun legacyVivoPairIsClassifiedAndConvertibleToAllTargets() {
        val item = MediaTaskItem(
            inputPath = "/tmp/IMG_001.jpg",
            displayName = "IMG_001.jpg",
            report = report(kind = FfiMediaKind.STILL_IMAGE, motionVersion = "vivo_live"),
            pairedVideoPath = "/tmp/IMG_001.mp4",
        )

        assertTrue(item.isVivoLivePair)
        assertTrue(item.isVivoLive)
        assertFalse(item.isLivePhoto)
        assertFalse(item.isMotionPhoto)
        assertTrue(item.isConvertible)

        assertFalse(item.alreadyMatchesTarget(TargetFormat.Auto))
        assertFalse(item.alreadyMatchesTarget(TargetFormat.LivePhoto))
        assertFalse(item.alreadyMatchesTarget(TargetFormat.MotionPhoto))
        assertFalse(item.alreadyMatchesTarget(TargetFormat.HuaweiLive))
        assertFalse(item.alreadyMatchesTarget(TargetFormat.VivoLive))
    }

    @Test
    fun newSingleFileVivoMotionMatchesOnlyVivoTarget() {
        val item = MediaTaskItem(
            inputPath = "/tmp/IMG_002.jpg",
            displayName = "IMG_002.jpg",
            report = report(kind = FfiMediaKind.MOTION_PHOTO, motionVersion = "vivo_live"),
        )

        assertFalse(item.isVivoLivePair)
        assertTrue(item.isVivoLive)
        assertTrue(item.isMotionPhoto)
        assertTrue(item.isConvertible)

        assertTrue(item.alreadyMatchesTarget(TargetFormat.VivoLive))
        assertFalse(item.alreadyMatchesTarget(TargetFormat.MotionPhoto))
        assertFalse(item.alreadyMatchesTarget(TargetFormat.HuaweiLive))
        assertFalse(item.alreadyMatchesTarget(TargetFormat.LivePhoto))
    }

    @Test
    fun appleLivePhotoPairMatchesOnlyLivePhotoTarget() {
        val item = MediaTaskItem(
            inputPath = "/tmp/IMG_003.heic",
            displayName = "IMG_003.heic",
            report = report(kind = FfiMediaKind.LIVE_PHOTO_IMAGE, imageFormat = "heic", assetId = "ABC"),
            pairedVideoPath = "/tmp/IMG_003.mov",
        )

        assertTrue(item.isLivePhoto)
        assertFalse(item.isVivoLivePair)
        assertTrue(item.isConvertible)

        assertTrue(item.alreadyMatchesTarget(TargetFormat.LivePhoto))
        assertFalse(item.alreadyMatchesTarget(TargetFormat.MotionPhoto))
        assertFalse(item.alreadyMatchesTarget(TargetFormat.HuaweiLive))
        assertFalse(item.alreadyMatchesTarget(TargetFormat.VivoLive))
    }
}
