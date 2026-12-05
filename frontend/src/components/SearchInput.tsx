"use client";

import { useEffect, useState } from "react";

import { Input } from "@/components/ui/Field";

const DEBOUNCE_MS = 300;

/** Search field shared by the dashboard admin sections (Pages, Users, Blogs). It calls onChange
 * with a debounce, so it does not send a request for every typed character. */
export function SearchInput({
  value,
  onChange,
  placeholder,
}: {
  value: string;
  onChange: (value: string) => void;
  placeholder: string;
}) {
  const [draft, setDraft] = useState(value);

  useEffect(() => {
    const timeout = window.setTimeout(() => onChange(draft), DEBOUNCE_MS);
    return () => window.clearTimeout(timeout);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [draft]);

  return (
    <Input
      type="search"
      value={draft}
      onChange={(e) => setDraft(e.target.value)}
      placeholder={placeholder}
      className="max-w-xs"
      aria-label={placeholder}
    />
  );
}
