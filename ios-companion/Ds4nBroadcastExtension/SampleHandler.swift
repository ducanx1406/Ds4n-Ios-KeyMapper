// Copyright (c) 2026 Ds4n — Licensed under the MIT License. See ../../LICENSE and ../../NOTICE.md.

import CoreImage
import ReplayKit
import UIKit

class SampleHandler: RPBroadcastSampleHandler {
    private let ciContext = CIContext()
    private var lastFrameTs: CFTimeInterval = 0

    override func broadcastStarted(withSetupInfo setupInfo: [String: NSObject]?) {
        // Ready to capture ReplayKit video frames for Ds4n Companion
    }

    override func processSampleBuffer(_ sampleBuffer: CMSampleBuffer, with sampleBufferType: RPSampleBufferType) {
        guard sampleBufferType == .video else { return }
        let now = CACurrentMediaTime()
        // Cap preview encoding at ~30 FPS to conserve iPhone battery/thermals
        guard now - lastFrameTs >= (1.0 / 30.0) else { return }
        lastFrameTs = now

        guard let imageBuffer = CMSampleBufferGetImageBuffer(sampleBuffer) else { return }
        let ciImage = CIImage(cvImageBuffer: imageBuffer)
        guard let cgImage = ciContext.createCGImage(ciImage, from: ciImage.extent) else { return }
        let _jpegData = UIImage(cgImage: cgImage).jpegData(compressionQuality: 0.6)
        // Frame bytes ready for local USB/socket transport when paired with a companion listener
        _ = _jpegData
    }
}
