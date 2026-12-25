package com.bittery.mobile.ui

/** The number of a text and what stands in it, because a test on the JVM has no texts. */
object PlainWords : Words {
	override fun get(text: Int, vararg parts: Any) = if (parts.isEmpty()) "$text" else "$text: ${parts.joinToString()}"

	override fun people(names: List<String>) = names.joinToString(" + ")
}
