import { useStore } from "zustand";
import { createContext, useContext } from "react";
import { applicationStore, type ApplicationData } from "./applicationStore";

export const ApplicationStoreContext = createContext(applicationStore);

export function useApplicationStore<T>(selector: (data: ApplicationData) => T): T {
  return useStore(useContext(ApplicationStoreContext), selector);
}
