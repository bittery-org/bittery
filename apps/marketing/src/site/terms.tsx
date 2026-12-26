const TERMS =
	/(E-Mail(?:-[A-ZÄÖÜ][a-zäöüß]+)?|IP-Adressen?|ZIP-Datei|IP address(?:es)?|ZIP file|SHA-\d+|AES-\d+-GCM|ML-KEM(?:-\d+)?|SRP-6a|A-Eintrag)/g;

/** A text in which terms like "E-Mail" do not break at their hyphen. */
export const Terms = ({ children }: { children: string }) =>
	children.split(TERMS).map((piece, i) =>
		i % 2 ? (
			<span className="nowrap" key={`${i}-${piece}`}>
				{piece}
			</span>
		) : (
			piece
		),
	);

/** The same for HTML that comes out of Markdown. */
export const keepTermsTogether = (html: string) =>
	html.replace(TERMS, '<span class="nowrap">$&</span>');
