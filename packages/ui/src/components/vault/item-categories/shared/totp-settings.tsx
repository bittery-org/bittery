import { useI18n } from "@bittery/i18n/react";
import type { TotpAlgorithm, TotpDigits } from "@bittery/shared/types";
import { useState } from "react";
import {
	IconSettings,
	IconChevronDown,
	IconChevronRight,
} from "../../../../icons";
import { Input } from "../../../input";
import { Label } from "../../../label";
import {
	Select,
	SelectContent,
	SelectItem,
	SelectTrigger,
	SelectValue,
} from "../../../select";

interface TotpAdvancedSettingsProps {
	algorithm: TotpAlgorithm;
	digits: TotpDigits;
	period: number;
	onAlgorithmChange: (algorithm: TotpAlgorithm) => void;
	onDigitsChange: (digits: TotpDigits) => void;
	onPeriodChange: (period: number) => void;
}

export function TotpAdvancedSettings({
	algorithm,
	digits,
	period,
	onAlgorithmChange,
	onDigitsChange,
	onPeriodChange,
}: TotpAdvancedSettingsProps) {
	const { m } = useI18n();
	const algorithms: { value: TotpAlgorithm; label: string }[] = [
		{
			value: "SHA1",
			label: m.vaults_detail_items_totp_settings_option_algorithm_sha1(),
		},
		{
			value: "SHA256",
			label: m.vaults_detail_items_totp_settings_option_algorithm_sha256(),
		},
		{
			value: "SHA512",
			label: m.vaults_detail_items_totp_settings_option_algorithm_sha512(),
		},
	];
	const codeLengths: { value: TotpDigits; label: string }[] = [
		{ value: 6, label: m.vaults_detail_items_totp_settings_option_digits_6() },
		{ value: 7, label: m.vaults_detail_items_totp_settings_option_digits_7() },
		{ value: 8, label: m.vaults_detail_items_totp_settings_option_digits_8() },
	];
	const [showAdvanced, setShowAdvanced] = useState(false);

	return (
		<div className="overflow-hidden rounded-lg border bg-card">
			<button
				type="button"
				onClick={() => setShowAdvanced(!showAdvanced)}
				className="flex w-full items-center justify-between px-3 py-2.5 text-left transition-colors hover:bg-foreground/4 focus-visible:bg-foreground/4 focus-visible:outline-none focus-visible:ring-[3px] focus-visible:ring-ring/30 focus-visible:ring-inset"
			>
				<div className="flex items-center gap-2">
					<IconSettings className="size-4 text-muted-foreground" />
					<span className="font-medium text-sm">
						{m.vaults_detail_items_totp_settings_title()}
					</span>
				</div>
				{showAdvanced ? (
					<IconChevronDown className="size-4 text-muted-foreground" />
				) : (
					<IconChevronRight className="size-4 text-muted-foreground" />
				)}
			</button>

			{showAdvanced && (
				<div className="border-t p-3">
					<p className="mb-3 text-muted-foreground text-xs">
						{m.vaults_detail_items_totp_settings_description()}
					</p>
					<div className="grid grid-cols-3 gap-3">
						<div className="space-y-2">
							<Label>
								{m.vaults_detail_items_totp_settings_field_algorithm()}
							</Label>
							<Select
								items={algorithms}
								value={algorithm}
								onValueChange={onAlgorithmChange}
							>
								<SelectTrigger>
									<SelectValue />
								</SelectTrigger>
								<SelectContent>
									{algorithms.map((option) => (
										<SelectItem key={option.value} value={option.value}>
											{option.label}
										</SelectItem>
									))}
								</SelectContent>
							</Select>
						</div>
						<div className="space-y-2">
							<Label>
								{m.vaults_detail_items_totp_settings_field_code_length()}
							</Label>
							<Select
								items={codeLengths}
								value={digits}
								onValueChange={onDigitsChange}
							>
								<SelectTrigger>
									<SelectValue />
								</SelectTrigger>
								<SelectContent>
									{codeLengths.map((option) => (
										<SelectItem key={option.value} value={option.value}>
											{option.label}
										</SelectItem>
									))}
								</SelectContent>
							</Select>
						</div>
						<div className="space-y-2">
							<Label>
								{m.vaults_detail_items_totp_settings_field_refresh()}
							</Label>
							<Input
								type="number"
								min={15}
								max={120}
								value={period}
								onChange={(e) => onPeriodChange(Number(e.target.value))}
							/>
						</div>
					</div>
				</div>
			)}
		</div>
	);
}
