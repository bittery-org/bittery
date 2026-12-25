package com.bittery.mobile.ui.team

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.maxLengthTrim
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.TeamPageDetails
import com.bittery.mobile.platform.OwnPicture
import com.bittery.mobile.ui.components.Avatar
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Field
import com.bittery.mobile.ui.components.FormFrame
import com.bittery.mobile.ui.components.FormHead
import com.bittery.mobile.ui.components.NameAbove
import com.bittery.mobile.ui.components.PictureButton
import com.bittery.mobile.ui.components.vaultPicture
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Sizes

/** Core takes no longer one. */
private const val LONGEST_NAME = 200

@Composable
fun TeamPicture(name: String, picture: ImageBitmap?, size: Dp = Sizes.spacingTile) = Avatar(name, size = size, picture = picture, shape = Shapes.mark)

/** What the Team is called and how it looks. Whoever is invited reads it first. */
@Composable
fun TeamLookScreen(model: TeamViewModel, team: TeamPageDetails, onBack: () -> Unit) {
	val name = rememberTextFieldState(team.name)
	var picture by remember { mutableStateOf<OwnPicture?>(null) }
	var isPictureGone by remember { mutableStateOf(false) }
	val stored = vaultPicture(team.imageUrl).takeUnless { isPictureGone }
	val written = name.text.trim().toString()
	FormFrame(
		button = {
			Button(
				stringResource(R.string.save),
				{ model.save(written, picture, isPictureGone, onBack) },
				kind = ButtonKind.Main,
				size = ButtonSize.Wide,
				isEnabled = written.isNotEmpty(),
				busy = if (model.isBusy(TeamViewModel.ITSELF)) stringResource(R.string.form_saving) else null,
			)
		},
	) {
		FormHead(stringResource(R.string.team_itself), onBack)
		Field(
			name,
			stringResource(R.string.team_name),
			hint = stringResource(R.string.team_itself_text),
			keyboard = KeyboardOptions(KeyboardCapitalization.Words),
			transformation = InputTransformation.maxLengthTrim(LONGEST_NAME),
		)
		NameAbove(stringResource(R.string.team_picture)) {
			Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
				TeamPicture(written, picture?.bitmap?.asImageBitmap() ?: stored, 48.dp)
				PictureButton(
					hasPicture = picture != null || (team.imageUrl != null && !isPictureGone),
					onChoose = { picture = it },
					onRemove = {
						picture = null
						isPictureGone = true
					},
				)
			}
		}
	}
}
