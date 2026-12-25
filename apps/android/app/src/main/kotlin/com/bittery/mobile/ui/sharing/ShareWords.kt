package com.bittery.mobile.ui.sharing

import android.text.format.DateFormat
import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.ShareExpiration
import com.bittery.mobile.core.protocol.ShareLinkStatus
import com.bittery.mobile.core.protocol.ShareLinkSummary
import java.time.Duration
import java.time.LocalDate
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit
import java.util.Date
import java.util.Locale

/** How long a link can be valid. The Server knows two weeks as well, but nobody needs five to choose from. */
enum class ShareTime(val expires: ShareExpiration, val length: Duration, @StringRes val label: Int) {
	Hour(ShareExpiration._1hour, Duration.ofHours(1), R.string.share_for_hour),
	Day(ShareExpiration._1day, Duration.ofDays(1), R.string.share_for_day),
	Week(ShareExpiration._7days, Duration.ofDays(7), R.string.share_for_week),
	Month(ShareExpiration._30days, Duration.ofDays(30), R.string.share_for_month),
}

/** "on Thursday, 31 December at 10:24", on the clock of the person who reads it. */
@Composable
fun momentOf(moment: OffsetDateTime): String {
	val here = moment.atZoneSameInstant(ZoneId.systemDefault())
	val time = DateFormat.getTimeFormat(LocalContext.current).format(Date.from(here.toInstant()))
	if (here.toLocalDate() == LocalDate.now()) return stringResource(R.string.moment_today, time)
	val locale = LocalResources.current.configuration.locales[0]
	return stringResource(R.string.moment_on, here.format(dayFormat(locale)), time)
}

private fun dayFormat(locale: Locale) = DateTimeFormatter.ofPattern(DateFormat.getBestDateTimePattern(locale, "EEEEdMMMM"), locale)

/** How long a link still opens something, in the largest unit that says it. */
sealed interface Left {
	data class Days(val count: Int) : Left

	data object Tomorrow : Left

	data class Hours(val count: Int) : Left

	data object Minutes : Left

	data object Nothing : Left
}

fun leftUntil(expiresAt: OffsetDateTime, now: OffsetDateTime, zone: ZoneId): Left {
	val left = Duration.between(now, expiresAt)
	if (left.isNegative || left.isZero) return Left.Nothing
	val days = ChronoUnit.DAYS.between(now.atZoneSameInstant(zone).toLocalDate(), expiresAt.atZoneSameInstant(zone).toLocalDate()).toInt()
	if (days > 1) return Left.Days(days)
	if (days == 1) return Left.Tomorrow
	val hours = left.plusMinutes(30).toHours().toInt()
	return if (hours < 1) Left.Minutes else Left.Hours(hours)
}

/** How long a link still opens something, or why it does not any more. */
@Composable
fun validityOf(link: ShareLinkSummary): String =
	when (link.status) {
		ShareLinkStatus.Expired -> stringResource(R.string.share_link_expired)
		ShareLinkStatus.Exhausted -> stringResource(R.string.share_link_used)
		ShareLinkStatus.Revoked -> stringResource(R.string.share_link_revoked)
		ShareLinkStatus.Active -> validUntil(link.expiresAt)
	}

@Composable
fun validUntil(expiresAt: String): String =
	when (val left = leftUntil(OffsetDateTime.parse(expiresAt), OffsetDateTime.now(), ZoneId.systemDefault())) {
		is Left.Days -> stringResource(R.string.share_left_days, left.count)
		Left.Tomorrow -> stringResource(R.string.share_left_tomorrow)
		is Left.Hours -> if (left.count == 1) stringResource(R.string.share_left_hour) else stringResource(R.string.share_left_hours, left.count)
		Left.Minutes -> stringResource(R.string.share_left_minutes)
		Left.Nothing -> stringResource(R.string.share_link_expired)
	}

@Composable
fun openedWord(times: Int): String =
	when (times) {
		0 -> stringResource(R.string.share_opened_never)
		1 -> stringResource(R.string.share_opened_once)
		2 -> stringResource(R.string.share_opened_twice)
		else -> stringResource(R.string.share_opened_times, times)
	}

@Composable
fun whoMay(link: ShareLinkSummary): String =
	link.allowedEmail?.let { stringResource(R.string.share_only, it) } ?: stringResource(R.string.share_anyone)
