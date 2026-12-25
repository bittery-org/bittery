import SwiftUI

extension ItemStep {
	var label: LocalizedStringResource {
		switch self {
		case .address: .itemStepAddress
		case .username: .itemStepUsername
		case .password: .itemStepPassword
		case .code: .itemStepCode
		case .number: .itemStepNumber
		case .expiry: .itemStepExpiry
		case .cvv: .itemStepCvv
		case .note: .itemStepNote
		case .postalAddress: .itemStepPostalAddress
		}
	}

	var isSecret: Bool {
		switch self {
		case .password, .code, .number, .cvv, .note: true
		case .address, .username, .expiry, .postalAddress: false
		}
	}
}

/// Copies one value of an Item, and remembers what somebody probably wants next.
@MainActor @Observable
final class Copier {
	struct Copy: Equatable {
		let place: String
		let isSecret: Bool
		let at: Date
	}

	/// Whoever has copied one step often wants the next one. It is a little brighter for this long.
	private static let nextFor = Duration.seconds(180)

	private(set) var last: Copy?
	private(set) var next: (itemId: String, step: ItemStep)?
	private var forgetting: Task<Void, Never>?
	private let core: any CoreClient
	private let accountId: String
	private let messages: Messages
	private let put: (String, Bool) -> Void

	init(
		core: any CoreClient, accountId: String, messages: Messages,
		put: @escaping (String, Bool) -> Void = { Clipboard.copy($0, isSecret: $1) }
	) {
		(self.core, self.accountId, self.messages, self.put) = (core, accountId, messages, put)
	}

	static func place(_ itemId: String, _ name: String) -> String { "\(itemId):\(name)" }

	/// The value goes from Core to the clipboard and is kept nowhere in between.
	func copy(_ step: ItemStep, of item: ListedItem) async {
		let request: RuntimeRequest = step == .code
			? .itemTotp(accountId: accountId, itemId: item.itemId)
			: .readItemValue(accountId: accountId, itemId: item.itemId, step: step)
		switch await core.request(request) {
		case .succeeded(.itemTotp(let value)), .succeeded(.itemValueRead(let value)):
			await copy(value, of: item.itemId, named: step.rawValue, isSecret: step.isSecret)
			follow(step, of: item)
		case .failed(let error): messages.problem(error.code.text)
		case .succeeded: messages.problem(.mobileErrorUnexpected)
		}
	}

	func copy(_ text: String, of itemId: String, named name: String, isSecret: Bool) async {
		put(text, of: itemId, named: name, isSecret: isSecret)
		_ = await core.request(.noteItemUsed(accountId: accountId, itemId: itemId))
	}

	/// A secret that is no value of the Item itself, like a link to it.
	func copySecret(_ text: String, of itemId: String, named name: String) { put(text, of: itemId, named: name, isSecret: true) }

	private func put(_ text: String, of itemId: String, named name: String, isSecret: Bool) {
		put(text, isSecret)
		last = Copy(place: Self.place(itemId, name), isSecret: isSecret, at: .now)
		AccessibilityNotification.Announcement(String(localized: .uiCopied)).post()
	}

	private func follow(_ step: ItemStep, of item: ListedItem) {
		forgetting?.cancel()
		let after = item.steps.drop { $0 != step }.dropFirst().first
		next = after.map { (item.itemId, $0) }
		forgetting = Task {
			try? await Task.sleep(for: Self.nextFor)
			if !Task.isCancelled { next = nil }
		}
	}
}

/// The sign for copying. It becomes a tick for a moment.
struct CopySign: View {
	let place: String
	var sign: ImageResource = .lucideCopy
	var size: CGFloat = 18
	@Environment(Copier.self) private var copier
	@State private var isFresh = false

	var body: some View {
		Sign(isFresh ? .lucideCheck : sign, size: size)
			.contentTransition(.opacity)
			.sensoryFeedback(.success, trigger: isFresh) { _, isFresh in isFresh }
			.onChange(of: copier.last) { _, last in isFresh = last?.place == place }
			.task(id: copier.last) {
				guard isFresh || copier.last?.place == place, copier.last.map({ $0.at.timeIntervalSinceNow > -2 }) == true else { return }
				try? await Task.sleep(for: .seconds(2))
				if !Task.isCancelled { isFresh = false }
			}
	}
}

/// What a value is called, and beside it how long a copy of it is still there.
struct ValueLabel: View {
	let text: String
	let place: String
	@Environment(\.look) private var look

	var body: some View {
		ViewThatFits(in: .horizontal) {
			HStack(spacing: 10) { parts }
			VStack(alignment: .leading, spacing: 0) { parts }
		}
		.foregroundStyle(look.inkQuiet)
	}

	@ViewBuilder private var parts: some View {
		Text(verbatim: text).writing(.tiny)
		CopyClock(place: place)
	}
}

/// "kopiert, noch 23 s"
private struct CopyClock: View {
	let place: String
	@Environment(Copier.self) private var copier

	var body: some View {
		if let last = copier.last, last.place == place, last.isSecret {
			TimelineView(.periodic(from: last.at, by: 1)) { time in
				let left = Int((Clipboard.seconds - time.date.timeIntervalSince(last.at)).rounded(.up))
				if left > 0 { Text(.itemCopiedFor(seconds: "\(left)")).writing(.tiny.tabular).lineLimit(1).accessibilityHidden(true) }
			}
		}
	}
}
