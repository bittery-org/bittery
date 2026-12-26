import Foundation

extension VaultProjection {
	var canWrite: Bool { role != .readOnly }
	/// Where there is little room.
	var short: String { shortForm ?? name }
	var isOwned: Bool { role == .owner }
	/// Whoever manages a Vault decides who sees it and how it looks.
	var isManaged: Bool { isOwned || role == .admin }
	var isShared: Bool { vaultType == .team }
	/// Nobody changes the owner, and admins do not change each other.
	func canChange(_ member: VaultMemberProjection) -> Bool {
		isShared && isManaged && !member.isYou && member.role != .owner && (isOwned || member.role != .admin)
	}
	/// For a moment a new one names nobody, and then it is whoever made it.
	var peopleCount: Int { max(1, members.count) }

	/// Whoever looks after the Vault, besides the person who asks.
	var host: String? {
		let others = members.filter { !$0.isYou }
		return (others.first { $0.role == .owner } ?? others.first { $0.role == .admin })?.name
	}

	/// "Für dich, Jonas und 3 weitere"
	var seenBy: LocalizedStringResource {
		if peopleCount == 1 { return .vaultSeenByYou }
		return .vaultFor(people: peopleWord(members.map { $0.isYou ? String(localized: .you) : firstName($0.name) }))
	}
}

extension VaultProjectionRole {
	var label: LocalizedStringResource {
		switch self {
		case .owner: .vaultsCommonRoleOwner
		case .admin: .vaultsCommonRoleAdmin
		case .member: .vaultsCommonRoleMember
		case .readOnly: .vaultsCommonRoleReadOnly
		}
	}
}

extension VaultColor {
	static let all: [VaultColor] = [.teal, .blue, .green, .ochre, .orange, .red, .pink, .gray]

	var label: LocalizedStringResource {
		switch self {
		case .teal: .colorTeal
		case .blue: .colorBlue
		case .green: .colorGreen
		case .ochre: .colorOchre
		case .orange: .colorOrange
		case .red: .colorRed
		case .pink: .colorPink
		case .gray: .colorGray
		}
	}
}

/// The signs a Vault can have. The name is what is stored, so it stays as it is.
let vaultSigns: [(name: String, label: LocalizedStringResource)] = [
	("person", .signPerson), ("heart", .signHeart), ("house", .signHouse), ("hammer", .signHammer), ("school", .signSchool),
	("briefcase", .signBriefcase), ("key", .signKey), ("shield", .signShield), ("folder", .signFolder), ("car", .signCar),
	("piggy_bank", .signPiggyBank), ("plane", .signPlane), ("music", .signMusic), ("games", .signGames), ("leaf", .signLeaf),
	("square_terminal", .signTerminal),
]

func firstName(_ name: String) -> String { name.split(separator: " ").first.map(String.init) ?? name }
