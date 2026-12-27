import { createContext, useContext } from "react";

/** What pages can ask of the frame around them. */
export interface Frame {
	focusSearch: () => void;
	newVault: () => void;
	/** Opens the dialog for a new person in the Team. */
	invite?: (() => void) | undefined;
}

export const FrameContext = createContext<Frame | null>(null);

export function useFrame(): Frame {
	const frame = useContext(FrameContext);
	if (!frame) throw new Error("A page needs the AppFrame around it.");
	return frame;
}
