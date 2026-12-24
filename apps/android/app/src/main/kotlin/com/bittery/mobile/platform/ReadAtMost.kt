package com.bittery.mobile.platform

import java.io.InputStream

/** Whoever sends more than [most] bytes does not fill the memory of the phone. */
fun InputStream.readAtMost(most: Int): ByteArray {
	val bytes = ByteArray(most)
	var size = 0
	while (size < most) {
		val more = read(bytes, size, most - size)
		if (more < 0) break
		size += more
	}
	return bytes.copyOf(size)
}
