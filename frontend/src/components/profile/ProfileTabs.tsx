"use client";

import type { ReactNode } from "react";
import { useState } from "react";

/** Posts, Blogs and Comments tabs of the public profile (mockup 3e). The content of
 * each tab arrives already rendered by the calling Server Component (no fetch here).
 * All three stay in the initial HTML, which is also good for indexing. The switch
 * shows and hides them with `hidden` instead of mounting and unmounting them. */
export function ProfileTabs({
  tabs,
}: {
  tabs: { id: string; label: string; count: number; content: ReactNode }[];
}) {
  const [active, setActive] = useState(tabs[0]?.id);

  return (
    <section className="flex flex-col gap-4">
      <div className="flex gap-1 border-b border-border">
        {tabs.map((tab) => (
          <button
            key={tab.id}
            type="button"
            onClick={() => setActive(tab.id)}
            className={`border-b-2 px-3.5 py-2 text-sm transition ${
              active === tab.id ? "border-primary font-medium text-foreground" : "border-transparent text-muted hover:text-foreground"
            }`}
          >
            {tab.label}
            <span className="ml-1 text-muted">· {tab.count}</span>
          </button>
        ))}
      </div>
      {tabs.map((tab) => (
        <div key={tab.id} hidden={active !== tab.id}>
          {tab.content}
        </div>
      ))}
    </section>
  );
}
