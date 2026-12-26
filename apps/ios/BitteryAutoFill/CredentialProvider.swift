import AuthenticationServices
import SwiftUI

/// Where iOS comes in. It always shows the prompt first: the extension has no key and knows nothing of an open app.
final class CredentialProvider: ASCredentialProviderViewController {
	/// Opens with the first question, and closes before the answer.
	private let core: any CoreClient = CoreAtHome.open(onlyAnswers: true)
	private var model: AutoFillModel?

	override func prepareCredentialList(for services: [ASCredentialServiceIdentifier]) { ask(Asked(passwordsFor: services)) }

	override func prepareCredentialList(
		for services: [ASCredentialServiceIdentifier], requestParameters: ASPasskeyCredentialRequestParameters
	) {
		ask(Asked(requestParameters, services: services))
	}

	override func prepareOneTimeCodeCredentialList(for services: [ASCredentialServiceIdentifier]) { ask(Asked(codesFor: services)) }

	/// Nobody gets anything without a face, a finger or the master password.
	override func provideCredentialWithoutUserInteraction(for request: any ASCredentialRequest) { fail(.userInteractionRequired) }

	override func prepareInterfaceToProvideCredential(for request: any ASCredentialRequest) {
		guard let asked = Asked(request) else { return fail(.credentialIdentityNotFound) }
		ask(asked, Suggested(record: request.credentialIdentity.recordIdentifier))
	}

	override func prepareInterface(forPasskeyRegistration request: any ASCredentialRequest) {
		guard let asked = Asked(new: request) else { return fail(.failed) }
		ask(asked)
	}

	/// Somebody has just turned it on in the settings of iOS.
	override func prepareInterfaceForExtensionConfiguration() {
		show(SuggestionsQuestion { [weak self] in
			Task {
				if Home.suggests != true { await Suggestions.beside.empty() }
				self?.extensionContext.completeExtensionConfigurationRequest()
			}
		})
	}

	private func ask(_ asked: Asked, _ suggested: Suggested? = nil) {
		let model = AutoFillModel(core: core, asked: asked, suggested: suggested, suggestions: .beside, activeId: StoredActiveAccount().id) { [weak self] answer in
			self?.give(answer, asked)
		}
		self.model = model
		show(AutoFillView(model: model))
	}

	private func show(_ content: some View) {
		let page = UIHostingController(rootView: content)
		addChild(page)
		page.view.frame = view.bounds
		page.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
		view.addSubview(page.view)
		page.didMove(toParent: self)
	}

	private func give(_ answer: Answer, _ asked: Asked) {
		Task {
			// iOS can stop the process with the answer, and nothing may be open or locked by then.
			await model?.finish()
			await core.shutdown()
			switch (answer, asked) {
			case (.password(let userName, let password), _):
				extensionContext.completeRequest(withSelectedCredential: ASPasswordCredential(user: userName, password: password))
			case (.code(let code), _): extensionContext.completeOneTimeCodeRequest(using: ASOneTimeCodeCredential(code: code), completionHandler: nil)
			case (.signedIn(let made), .passkey(let passkey, _)):
				extensionContext.completeAssertionRequest(
					using: ASPasskeyAssertionCredential(
						userHandle: made.userHandle, relyingParty: passkey.rpId, signature: made.signature, clientDataHash: passkey.clientDataHash,
						authenticatorData: made.authenticatorData, credentialID: made.credentialId),
					completionHandler: nil)
			case (.created(let made), .newPasskey(let passkey)):
				extensionContext.completeRegistrationRequest(
					using: ASPasskeyRegistrationCredential(
						relyingParty: passkey.rpId, clientDataHash: passkey.clientDataHash, credentialID: made.credentialId,
						attestationObject: made.attestationObject),
					completionHandler: nil)
			case (.exists, _): fail(.matchedExcludedCredential)
			case (.cancelled, _): fail(.userCanceled)
			default: fail(.failed)
			}
		}
	}

	private func fail(_ code: ASExtensionError.Code) { extensionContext.cancelRequest(withError: ASExtensionError(code)) }
}
