import SwiftUI

/// Two people changed this Item. Shows both versions, until somebody has said which one counts.
struct VersionQuestion: View {
	let item: OpenedItem
	let model: OpenItemModel
	/// Together with every other secret of the page.
	/// The secrets of both versions are shown together.
	static let secrets = "versions"
	let isShown: Bool
	@State private var isBusy = false
	@Environment(\.look) private var look

	var body: some View {
		let fields = item.content.differingFields
		VStack(alignment: .leading, spacing: 12) {
			(Text(.unsavedStatus).foregroundStyle(look.dangerInk) + Text(verbatim: ". ").foregroundStyle(look.dangerInk) + Text(asks(fields)))
				.writing(.row)
			version(.own, name: String(localized: .versionYours), fields)
			look.line.frame(height: 1)
			version(.theirs, name: String(localized: theirs), fields)
			if fields.contains(where: { $0.id == "password" }) {
				(Text(item.listed.website.map { .versionTryAt(website: $0) } ?? .versionTry) + Text(verbatim: " ") + Text(.versionEarlier))
					.writing(.small).foregroundStyle(look.inkQuiet)
			}
			if fields.contains(where: \.isSecret) {
				QuietLink(isShown ? .versionHideBoth : .versionShowBoth) { model.toggle(Self.secrets) }
			}
		}
		.padding(16)
		.surface(.inner, look.quiet)
		.disabled(isBusy)
	}

	private func version(_ keep: VersionToKeep, name: String, _ fields: [DifferingField]) -> some View {
		VStack(alignment: .leading, spacing: 6) {
			HStack {
				Text(verbatim: name).writing(.row.medium).accessibilityAddTraits(.isHeader)
				Spacer()
				Button { choose(keep) } label: { Text(.versionTake) }.bitteryButton()
					.accessibilityLabel(Text(.versionTakeNamed(version: name)))
			}
			ForEach(fields) { field in
				let text = keep == .own ? field.own : field.theirs
				HStack(alignment: .firstTextBaseline) {
					VStack(alignment: .leading, spacing: 0) {
						if fields.count > 1 { Text(verbatim: field.label).writing(.tiny).foregroundStyle(look.inkQuiet) }
						if !field.isSecret { Text(verbatim: text).writing(.row) }
						else if isShown { ShownSecret(text: text) }
						else { HiddenSecret(length: 12) }
					}
					Spacer(minLength: 0)
				}
			}
		}
	}

	private func choose(_ keep: VersionToKeep) {
		isBusy = true
		Task {
			await model.choose(keep)
			isBusy = false
		}
	}

	/// Nobody else, if it was this person on another Device.
	private var other: String? {
		switch item.content.changedBy {
		case .you: nil
		case .member(let name): name.split(separator: " ").first.map(String.init) ?? name
		case .formerMember: String(localized: .versionSomebody)
		}
	}

	private var theirs: LocalizedStringResource {
		switch item.content.changedBy {
		case .you: .versionOtherDevice
		case .member: .versionOf(name: other ?? "")
		case .formerMember: .versionOfSomebody
		}
	}

	private func asks(_ fields: [DifferingField]) -> LocalizedStringResource {
		let isPassword = fields.map(\.id) == ["password"]
		guard let other else { return isPassword ? .versionPasswordDevice : .versionSeveralDevice }
		let when = String(localized: distance)
		return isPassword ? .versionPassword(name: other, when: when) : .versionSeveral(name: other, when: when)
	}

	/// How long before or after this person the other one was.
	private var distance: LocalizedStringResource {
		guard let own = item.content.ownVersion.flatMap({ moment($0.changedAt) }), let other = moment(item.content.updatedAt),
			abs(own.timeIntervalSince(other)) >= 60
		else { return .versionSameTime }
		let time = Duration.seconds(abs(own.timeIntervalSince(other)))
			.formatted(.units(allowed: [.days, .hours, .minutes], width: .wide, maximumUnitCount: 1))
		return other < own ? .versionBefore(time: time) : .versionAfter(time: time)
	}
}
