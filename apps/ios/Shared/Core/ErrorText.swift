import Foundation

extension RuntimeErrorCode {
	/// What a person reads for each code. A lost answer looks like a failure although the Server may have
	/// applied the change, so only `notApplied` says that nothing was done.
	var text: LocalizedStringResource {
		switch self {
		case .runtimeClosed: .mobileErrorStopped
		case .cancelled: .errorInterrupted
		case .accountMissing: .mobileErrorAccountUnavailable
		case .accountAlreadyInstalled: .errorAccountAlreadyHere
		case .authenticationRequired: .errorUnlockAgain
		case .authenticationUnavailable: .mobileErrorUnexpected
		case .credentialUnavailable: .errorSecretKeyNeeded
		case .storageUnavailable: .mobileErrorStorage
		case .retryableTransport: .errorServerProblem
		case .versionEvidenceUnavailable: .errorVaultUpdating
		case .authorityMissing: .mobileErrorGone
		case .accessDenied: .errorNotAllowed
		case .serverClosed: .errorServerClosed
		case .accountLocked: .errorAccountLocked
		case .readOnly: .errorReadOnly
		case .quotaExceeded: .errorLimitReached
		case .sizeRejected: .errorTooLarge
		case .sourceFailure: .errorFileUnreadable
		case .sinkFailure: .errorFileNotSaved
		case .invariantViolation: .mobileErrorUnexpected
		case .recipientKeyChanged: .errorRecipientKeyChanged
		case .credentialsRejected: .errorMasterPasswordWrong
		case .accountDeleted: .errorAccountDeleted
		case .notApplied: .errorNotApplied
		case .outcomeUnknown: .errorOutcomeUnknown
		case .rateLimited: .errorTooOften
		case .connectionRequired: .errorNoAnswer
		case .vaultKeySuperseded: .errorVaultKeyReplaced
		case .vaultMembersChanged: .errorVaultMembersChanged
		case .vaultKeyUnconfirmed: .errorVaultKeyUnconfirmed
		case .travelModeOn: .errorTravelModeOn
		}
	}
}
