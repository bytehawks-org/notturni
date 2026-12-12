import { describe, expect, it } from "vitest";

import { displayValue } from "@/components/blog/PostCustomFields";

const yesNo = { yes: "Yes", no: "No" };
const f = (field_type: string, value: string | number | boolean) =>
  ({ key: "k", label: "K", field_type, value }) as Parameters<typeof displayValue>[0];

describe("displayValue", () => {
  it("formats the values by type and locale", () => {
    expect(displayValue(f("boolean", false), "en", yesNo)).toBe("No");
    expect(displayValue(f("date", "2026-03-01"), "en", yesNo)).toBe("March 1, 2026");
    expect(displayValue(f("number", 1234.5), "it", yesNo)).toBe("1234,5");
    expect(displayValue(f("text", "Roma"), "it", yesNo)).toBe("Roma");
  });
});
