package com.bittery.mobile.ui

import android.content.res.Resources
import android.icu.text.ListFormatter
import androidx.annotation.StringRes
import com.bittery.mobile.R

/** The texts of the app, for what lives above the pages. */
interface Words {
	fun get(@StringRes text: Int, vararg parts: Any): String

	/** "Jonas and Mila" */
	fun people(names: List<String>): String
}

class AppWords(private val read: () -> Resources) : Words {
	constructor(resources: Resources) : this({ resources })

	private val resources
		get() = read()

	override fun get(text: Int, vararg parts: Any): String = resources.getString(text, *parts)

	override fun people(names: List<String>) = resources.peopleWord(names)
}

/** "a.pdf, b.pdf and c.pdf" */
fun Resources.list(words: List<String>): String = ListFormatter.getInstance(configuration.locales[0]).format(words)

/** "you, Jonas and Mila". From [shown] + 2 names on it says "and 3 more". */
fun Resources.peopleWord(names: List<String>, shown: Int = 4): String {
	val some = if (names.size <= shown + 1) names else names.take(shown) + getString(R.string.more_people, "${names.size - shown}")
	return list(some)
}
