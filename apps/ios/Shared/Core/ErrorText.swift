import Foundation

extension RuntimeErrorCode {
	/// What a person reads for each code. A lost answer looks like a failure although the Server may have
	/// applied the change, so only `notApplied` says that nothing was done.
	var text: LocalizedStringResource {
		switch self {
		case .runtimeClosed: .mobileErrorStopped
		case .cancelled: .errorInterrupted
		case .accountMissing: .mobileErrorAccountUnavailable
		case .authenticationRequired: .errorUnlockAgain
		case .authenticationUnavailable: .mobileErrorUnexpected
		case .credentialUnavailable: .errorSecretKeyNeeded
		case .storageUnavailable: .mobileErrorStorage
		case .retryableTransport: .errorServerProblem
		case .versionEvidenceUnavailable: .errorVaultUpdating
		case .authorityMissing: .mobileErrorGone
		case .accessDenied: .errorNotAllowed
		case .serverClosed: .errorServerClosed
		case .serverKeyMismatch: .errorServerKeyMismatch
		case .serverNameUnknown: .errorServerNameUnknown
		case .accountLocked: .errorAccountLocked
		case .readOnly: .errorReadOnly
		case .fileTooLarge: .errorFileTooLarge
		case .fileLimitReached: .errorFileLimit
		case .sizeRejected: .errorTooLarge
		case .sourceFailure: .errorFileUnreadable
		case .sinkFailure: .errorFileNotSaved
		case .invariantViolation: .mobileErrorUnexpected
		case .recipientKeyChanged: .errorRecipientKeyChanged
		case .credentialsRejected: .errorMasterPasswordWrong
		case .masterPasswordUnchanged: .errorMasterPasswordUnchanged
		case .accountDeleted: .errorAccountDeleted
		case .notApplied: .errorNotApplied
		case .outcomeUnknown: .errorOutcomeUnknown
		case .rateLimited: .errorTooOften
		case .connectionRequired: .errorNoAnswer
		case .vaultKeySuperseded: .errorVaultKeyReplaced
		case .vaultMembersChanged: .errorVaultMembersChanged
		case .vaultHasChanged: .errorVaultHasChanged
		case .vaultNotCreated: .errorVaultNotCreated
		case .vaultKeyUnconfirmed: .errorVaultKeyUnconfirmed
		case .travelModeOn: .errorTravelModeOn
		}
	}
}

extension RuntimeError {
	/// Some limits last for hours, so a time that the Server knows is named. So is how much room there is for files.
	var text: LocalizedStringResource {
		if code == .fileLimitReached, let megabytes = teamPageProblem?.limitMegabytes {
			return .errorFileLimitOf(size: (Int64(megabytes) * 1024 * 1024).formatted(.byteCount(style: .memory)))
		}
		guard code == .rateLimited, let seconds = teamPageProblem?.retryAfterSeconds else { return code.text }
		// The next full minute, with the day if that is not today.
		let time = Date.now.addingTimeInterval(Double(seconds) + 59)
		let isToday = Calendar.current.isDateInToday(time)
		return .errorTooOftenUntil(time: isToday ? time.formatted(date: .omitted, time: .shortened) : time.formatted(.dateTime.weekday(.wide).hour().minute()))
	}

	/// Some codes only say that it did not work, and then the page knows more.
	func said(or other: LocalizedStringResource) -> LocalizedStringResource {
		switch code {
		case .authenticationUnavailable, .notApplied, .invariantViolation, .accessDenied: other
		default: text
		}
	}
}
