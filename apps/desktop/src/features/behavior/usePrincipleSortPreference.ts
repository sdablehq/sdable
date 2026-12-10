import { useState } from "react";
import { readPrincipleSort, writePrincipleSort, type PrincipleSort } from "./principleSort";

export function usePrincipleSortPreference() {
  const [sort, setSort] = useState(readPrincipleSort);
  return [sort, (next: PrincipleSort) => {
    setSort(next);
    writePrincipleSort(next);
  }] as const;
}
