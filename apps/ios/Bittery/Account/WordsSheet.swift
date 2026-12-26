import SwiftUI

/// The own eight words. Whoever gives this person a Vault can look at the same ones.
struct WordsSheet: View {
	let team: TeamModel

	var body: some View {
		AccountSheet(title: .ownWords) {
			Paragraph(.ownWordsWhat)
			KeyWordsView(model: team, userId: nil)
			Paragraph(.ownWordsNoPassword)
		}
	}
}
