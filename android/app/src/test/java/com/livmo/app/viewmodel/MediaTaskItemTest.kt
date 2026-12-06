package com.livmo.app.viewmodel

import com.livmo.app.data.TargetFormat
import com.livmo.app.media.GalleryScanner
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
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

    @Test
    fun legacyVivoMp4PairWithoutMotionVersionStillClassifiedAsVivo() {
        val item = MediaTaskItem(
            inputPath = "/tmp/100001.jpg",
            displayName = "100001.jpg",
            report = report(kind = FfiMediaKind.STILL_IMAGE, motionVersion = null),
            pairedVideoPath = "/tmp/100002.mp4",
        )

        assertTrue(item.isVivoLivePair)
        assertFalse(item.isLivePhoto)
    }

    @Test
    fun smartAutoTargetFollowsAndroidAndVivoRules() {
        val apple = MediaTaskItem(
            inputPath = "/tmp/a.heic",
            displayName = "a.heic",
            report = report(kind = FfiMediaKind.LIVE_PHOTO_IMAGE, imageFormat = "heic"),
            pairedVideoPath = "/tmp/a.mov",
        )
        val google = MediaTaskItem(
            inputPath = "/tmp/g.jpg",
            displayName = "g.jpg",
            report = report(kind = FfiMediaKind.MOTION_PHOTO, motionVersion = "v1"),
        )
        val huawei = MediaTaskItem(
            inputPath = "/tmp/h.jpg",
            displayName = "h.jpg",
            report = report(kind = FfiMediaKind.MOTION_PHOTO, motionVersion = "huawei_live"),
        )
        val newVivo = MediaTaskItem(
            inputPath = "/tmp/vn.jpg",
            displayName = "vn.jpg",
            report = report(kind = FfiMediaKind.MOTION_PHOTO, motionVersion = "vivo_live"),
        )
        val legacyVivo = MediaTaskItem(
            inputPath = "/tmp/vl.jpg",
            displayName = "vl.jpg",
            report = report(kind = FfiMediaKind.STILL_IMAGE, motionVersion = "vivo_live"),
            pairedVideoPath = "/tmp/vl.mp4",
        )

        // General Android: non-Google -> Google; Google -> Apple Live
        assertEquals(TargetFormat.MotionPhoto, resolveTargetFormat(TargetFormat.Auto, apple, vivoDevice = false))
        assertEquals(TargetFormat.MotionPhoto, resolveTargetFormat(TargetFormat.Auto, huawei, vivoDevice = false))
        assertEquals(TargetFormat.MotionPhoto, resolveTargetFormat(TargetFormat.Auto, newVivo, vivoDevice = false))
        assertEquals(TargetFormat.MotionPhoto, resolveTargetFormat(TargetFormat.Auto, legacyVivo, vivoDevice = false))
        assertEquals(TargetFormat.LivePhoto, resolveTargetFormat(TargetFormat.Auto, google, vivoDevice = false))

        // vivo / iQOO Android: non-new-vivo -> New vivo; New vivo -> Apple Live
        assertEquals(TargetFormat.VivoLive, resolveTargetFormat(TargetFormat.Auto, apple, vivoDevice = true))
        assertEquals(TargetFormat.VivoLive, resolveTargetFormat(TargetFormat.Auto, google, vivoDevice = true))
        assertEquals(TargetFormat.VivoLive, resolveTargetFormat(TargetFormat.Auto, huawei, vivoDevice = true))
        assertEquals(TargetFormat.VivoLive, resolveTargetFormat(TargetFormat.Auto, legacyVivo, vivoDevice = true))
        assertEquals(TargetFormat.LivePhoto, resolveTargetFormat(TargetFormat.Auto, newVivo, vivoDevice = true))

        assertTrue(isVivoDevice(manufacturer = "vivo", brand = "vivo"))
        assertTrue(isVivoDevice(manufacturer = "vivo", brand = "iQOO"))
        assertFalse(isVivoDevice(manufacturer = "Google", brand = "google"))
    }

    @Test
    fun extractsLegacyVivoLivePhotoPairingIdAndIgnoresMotionPhotoTag() {
        val legacyPayload = """{"com.android.camera.moduleid":"live_photo","com.android.camera.livephoto":"179654396250095440d400000000"}"""
            .toByteArray(Charsets.ISO_8859_1)
        assertEquals("179654396250095440d400000000", GalleryScanner.extractVivoLivePhotoIdFromBytes(legacyPayload))

        val newVivoPayload = """{"com.android.camera.livephoto":"motionphoto00010000000000000"}"""
            .toByteArray(Charsets.ISO_8859_1)
        assertNull(GalleryScanner.extractVivoLivePhotoIdFromBytes(newVivoPayload))
    }
}
