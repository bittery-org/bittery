import { useOpenCard } from "../frame/open-card";

/** Which Item is open, on every page: a search shows Items everywhere. */
export const useOpenItem = () => useOpenCard("itemId");
