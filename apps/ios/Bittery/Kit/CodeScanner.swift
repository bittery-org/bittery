@preconcurrency import AVFoundation
import SwiftUI

/// Looks for the code of a server or kit with the camera. Nothing of the picture is kept or sent. The camera is on only
/// while this sheet is open and somebody looks at the app.
struct CodeScanner: View {
	var readsAddress = false
	/// Answers whether this was what somebody looks for. If not, the camera goes on.
	let onRead: (String) async -> Bool
	@State private var camera = Camera.asking
	@State private var isOther = false
	@State private var isLooking = false
	@Environment(\.look) private var look
	@Environment(\.openURL) private var openURL
	@Environment(\.dismiss) private var dismiss

	private enum Camera { case asking, on, refused, missing }

	var body: some View {
		VStack(alignment: .leading, spacing: 0) {
			Text(title).writing(.lead).accessibilityAddTraits(.isHeader)
			switch camera {
			case .refused:
				said(readsAddress ? .serverScanRefused : .mobileCameraRefusedText)
				Button {
					if let settings = URL(string: UIApplication.openSettingsURLString) { openURL(settings) }
					dismiss()
				} label: { Text(.mobileOpenSettings) }
				.bitteryButton(.normal, .wide)
				.padding(.top, 16)
			case .missing: said(readsAddress ? .serverScanMissing : .kitScanMissingText)
			case .asking, .on:
				ZStack {
					Spinner(size: 20)
					if camera == .on { Viewfinder(onCode: read) }
				}
				.frame(maxWidth: .infinity)
				.aspectRatio(1, contentMode: .fit)
				.surface(.inner, look.well, look.shadowWell)
				.clipShape(.inner)
				.accessibilityHidden(true)
				.padding(.top, 14)
				if readsAddress { said(isOther ? .serverScanOther : .serverScanText) }
				else { said(isOther ? .kitScanOther : .kitScanText) }
			}
		}
		.task { camera = await ask() }
	}

	private var title: LocalizedStringResource {
		switch camera {
		case .refused: .kitScanRefusedTitle
		case .missing: .kitScanMissingTitle
		case .asking, .on: .kitScan
		}
	}

	private func said(_ text: LocalizedStringResource) -> some View {
		Text(text).writing(.row).foregroundStyle(look.inkSoft).padding(.top, 10)
			.accessibilityAddTraits(.updatesFrequently)
	}

	private func ask() async -> Camera {
		guard AVCaptureDevice.default(for: .video) != nil else { return .missing }
		return await AVCaptureDevice.requestAccess(for: .video) ? .on : .refused
	}

	/// One at a time: while one is looked at, whatever else the camera sees does not matter.
	private func read(_ code: String) {
		if isLooking { return }
		isLooking = true
		Task {
			isOther = await !onRead(code)
			isLooking = false
		}
	}
}

private struct Viewfinder: UIViewRepresentable {
	let onCode: (String) -> Void

	func makeUIView(context: Context) -> CameraView { CameraView() }

	func updateUIView(_ view: CameraView, context: Context) { view.onCode = onCode }

	static func dismantleUIView(_ view: CameraView, coordinator: ()) { view.stop() }
}

private final class CameraView: UIView, AVCaptureMetadataOutputObjectsDelegate {
	var onCode: (String) -> Void = { _ in }
	private let camera = CameraSession()

	override static var layerClass: AnyClass { AVCaptureVideoPreviewLayer.self }

	init() {
		super.init(frame: .zero)
		let preview = layer as? AVCaptureVideoPreviewLayer
		preview?.session = camera.session
		preview?.videoGravity = .resizeAspectFill
		camera.start(delegate: self)
	}

	required init?(coder: NSCoder) { nil }

	func stop() { camera.stop() }

	nonisolated func metadataOutput(
		_ output: AVCaptureMetadataOutput, didOutput objects: [AVMetadataObject], from connection: AVCaptureConnection
	) {
		guard let code = (objects.first as? AVMetadataMachineReadableCodeObject)?.stringValue else { return }
		// The session was told to call on the main thread.
		MainActor.assumeIsolated { onCode(code) }
	}
}

/// Starting and stopping a camera takes a while, so it happens on a queue of its own.
private final class CameraSession: @unchecked Sendable {
	let session = AVCaptureSession()
	private let queue = DispatchQueue(label: "com.bittery.mobile.camera")

	func start(delegate: any AVCaptureMetadataOutputObjectsDelegate & Sendable) {
		queue.async { [self] in
			guard session.inputs.isEmpty, let camera = AVCaptureDevice.default(for: .video),
				let input = try? AVCaptureDeviceInput(device: camera), session.canAddInput(input)
			else { return }
			let codes = AVCaptureMetadataOutput()
			guard session.canAddOutput(codes) else { return }
			session.addInput(input)
			session.addOutput(codes)
			codes.setMetadataObjectsDelegate(delegate, queue: .main)
			if codes.availableMetadataObjectTypes.contains(.qr) { codes.metadataObjectTypes = [.qr] }
			session.startRunning()
		}
	}

	func stop() { queue.async { [self] in session.stopRunning() } }
}
