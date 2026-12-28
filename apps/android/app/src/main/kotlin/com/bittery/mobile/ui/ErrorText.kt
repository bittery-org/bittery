package com.bittery.mobile.ui

import android.content.res.Resources
import androidx.annotation.StringRes
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.RuntimeError
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.platform.fileSize

/**
 * What a person reads for each code. A lost answer looks like a failure although the Server may have
 * applied the change, so only [RuntimeErrorCode.NotApplied] says that nothing was done.
 */
@get:StringRes
val RuntimeErrorCode.text: Int
	get() =
		when (this) {
			RuntimeErrorCode.RuntimeClosed -> R.string.mobile_error_stopped
			RuntimeErrorCode.Cancelled -> R.string.error_interrupted
			RuntimeErrorCode.AccountMissing -> R.string.mobile_error_account_unavailable
			RuntimeErrorCode.AuthenticationRequired -> R.string.error_unlock_again
			RuntimeErrorCode.AuthenticationUnavailable -> R.string.mobile_error_unexpected
			RuntimeErrorCode.CredentialUnavailable -> R.string.error_secret_key_needed
			RuntimeErrorCode.StorageUnavailable -> R.string.mobile_error_storage
			RuntimeErrorCode.RetryableTransport -> R.string.error_server_problem
			RuntimeErrorCode.VersionEvidenceUnavailable -> R.string.error_vault_updating
			RuntimeErrorCode.AuthorityMissing -> R.string.mobile_error_gone
			RuntimeErrorCode.AccessDenied -> R.string.error_not_allowed
			RuntimeErrorCode.ServerClosed -> R.string.error_server_closed
			RuntimeErrorCode.ServerKeyMismatch -> R.string.error_server_key_mismatch
			RuntimeErrorCode.ServerNameUnknown -> R.string.error_server_name_unknown
			RuntimeErrorCode.AccountLocked -> R.string.error_account_locked
			RuntimeErrorCode.ReadOnly -> R.string.error_read_only
			RuntimeErrorCode.FileTooLarge -> R.string.error_file_too_large
			RuntimeErrorCode.FileLimitReached -> R.string.error_file_limit
			RuntimeErrorCode.SizeRejected -> R.string.error_too_large
			RuntimeErrorCode.SourceFailure -> R.string.error_file_unreadable
			RuntimeErrorCode.SinkFailure -> R.string.error_file_not_saved
			RuntimeErrorCode.InvariantViolation -> R.string.mobile_error_unexpected
			RuntimeErrorCode.RecipientKeyChanged -> R.string.error_recipient_key_changed
			RuntimeErrorCode.CredentialsRejected -> R.string.error_master_password_wrong
			RuntimeErrorCode.MasterPasswordUnchanged -> R.string.error_master_password_unchanged
			RuntimeErrorCode.AccountDeleted -> R.string.error_account_deleted
			RuntimeErrorCode.NotApplied -> R.string.error_not_applied
			RuntimeErrorCode.OutcomeUnknown -> R.string.error_outcome_unknown
			RuntimeErrorCode.RateLimited -> R.string.error_too_often
			RuntimeErrorCode.ConnectionRequired -> R.string.error_no_answer
			RuntimeErrorCode.VaultKeySuperseded -> R.string.error_vault_key_replaced
			RuntimeErrorCode.VaultMembersChanged -> R.string.error_vault_members_changed
			RuntimeErrorCode.VaultHasChanged -> R.string.error_vault_has_changed
			RuntimeErrorCode.VaultNotCreated -> R.string.error_vault_not_created
			RuntimeErrorCode.VaultKeyUnconfirmed -> R.string.error_vault_key_unconfirmed
			RuntimeErrorCode.TravelModeOn -> R.string.error_travel_mode_on
		}

/** What a person reads about a failure. How much room there is for files is up to whoever runs the Server. */
data class Said(@StringRes private val text: Int, private val megabytes: Long? = null) {
	fun from(words: Resources): String =
		if (megabytes == null) words.getString(text)
		else words.getString(R.string.error_file_limit_of, fileSize(megabytes * 1024 * 1024, words.configuration.locales[0]))
}

val RuntimeError.said get() = Said(code.text, teamPageProblem?.limitMegabytes.takeIf { code == RuntimeErrorCode.FileLimitReached })
