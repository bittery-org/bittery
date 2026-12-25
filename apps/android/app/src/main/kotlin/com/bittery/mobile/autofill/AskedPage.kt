package com.bittery.mobile.autofill

import android.app.assist.AssistStructure
import android.app.assist.AssistStructure.ViewNode
import android.text.InputType
import android.view.View
import android.view.autofill.AutofillId

/** More of a page says no more about it. */
private const val MOST_WORDS = 600

/** The part of a screen that belongs to the field somebody is in: only fields with the same address. */
class AskedPage(val screen: Screen, val fields: List<PageField>)

class PageField(
	val id: AutofillId,
	val use: FieldUse,
	/** What somebody typed. Only for saving. */
	val typed: String,
)

private class Found(val node: ViewNode, val id: AutofillId, val address: String?)

/** `null` when a Login has nothing for any field. */
fun askedPage(structure: AssistStructure, focused: AutofillId): AskedPage? {
	val found = mutableListOf<Found>()
	val words = StringBuilder()
	fun look(node: ViewNode, around: String?) {
		// A frame of another website says so itself.
		val address = node.webDomain?.let { "${node.webScheme ?: "http"}://$it" } ?: around
		val id = node.autofillId
		if (id != null && node.autofillType == View.AUTOFILL_TYPE_TEXT && node.visibility == View.VISIBLE) found += Found(node, id, address)
		else if (isButton(node) && words.length < MOST_WORDS) words.append(node.text?.take(40) ?: "").append(' ')
		for (at in 0 until node.childCount) look(node.getChildAt(at), address)
	}
	for (at in 0 until structure.windowNodeCount) look(structure.getWindowNodeAt(at).rootViewNode, null)
	val uses = usesOf(found.map { describe(it.node) }, words.toString())
	val useful = found.zip(uses).mapNotNull { (field, use) -> use?.let { field to it } }
	val start = useful.find { it.first.id == focused } ?: useful.firstOrNull() ?: return null
	val address = start.first.address
	return AskedPage(
		Screen(structure.activityComponent.packageName, address),
		useful.filter { it.first.address == address }.map { (field, use) -> PageField(field.id, use, field.node.typed()) },
	)
}

private fun ViewNode.typed() = autofillValue?.takeIf { it.isText }?.textValue?.toString().orEmpty()

private fun isButton(node: ViewNode) =
	node.htmlInfo?.let { it.tag == "button" || it.tag == "form" } ?: (node.className?.endsWith("Button") == true)

private fun describe(node: ViewNode): AskedField {
	val html = node.htmlInfo?.attributes.orEmpty().associate { it.first to it.second.orEmpty() }
	val type = html["type"]
	val kind =
		when {
			type == "password" || type == null && isPassword(node.inputType) -> AskedField.Kind.Password
			type == "email" -> AskedField.Kind.Email
			type == "search" -> AskedField.Kind.Search
			type == null || type == "text" || type == "tel" || type == "number" -> AskedField.Kind.Text
			else -> AskedField.Kind.Other
		}
	val words = listOfNotNull(html["name"], html["id"], html["label"], html["placeholder"], html["aria-label"], node.idEntry, node.hint, node.contentDescription)
	val named = node.autofillHints.orEmpty().toList() + html["autocomplete"].orEmpty().split(' ')
	return AskedField(words.joinToString(" "), kind, named.filter(String::isNotEmpty), html["maxlength"]?.toIntOrNull() ?: node.maxTextLength.coerceAtLeast(0))
}

private fun isPassword(inputType: Int): Boolean {
	val variation = inputType and (InputType.TYPE_MASK_CLASS or InputType.TYPE_MASK_VARIATION)
	return variation in
		setOf(
			InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD,
			InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD,
			InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD,
			InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_VARIATION_PASSWORD,
		)
}
