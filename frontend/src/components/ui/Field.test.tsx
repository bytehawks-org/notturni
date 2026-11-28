import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { FieldHelp, FieldGroup, Input, Label } from "@/components/ui/Field";

describe("Field", () => {
  it("renders a short hint beside the label", () => {
    render(
      <FieldGroup>
        <Label htmlFor="subtitle" hint="0 / 64">
          Subtitle
        </Label>
        <Input id="subtitle" />
      </FieldGroup>
    );
    const label = screen.getByText("Subtitle").closest("label");
    expect(label).toHaveTextContent("0 / 64");
  });

  it("renders help text after the control, not inside the label", () => {
    const { container } = render(
      <FieldGroup>
        <Label htmlFor="slug">Slug</Label>
        <Input id="slug" aria-describedby="slug-help" />
        <FieldHelp id="slug-help">min 4 characters</FieldHelp>
      </FieldGroup>
    );
    const help = screen.getByText("min 4 characters");
    const input = screen.getByLabelText("Slug");
    expect(container.querySelector("label")).not.toContainElement(help);
    expect(input.compareDocumentPosition(help) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("links the help text to the control with aria-describedby", () => {
    render(
      <FieldGroup>
        <Label htmlFor="favicon">Favicon</Label>
        <Input id="favicon" aria-describedby="favicon-help" />
        <FieldHelp id="favicon-help">Optional icon</FieldHelp>
      </FieldGroup>
    );
    const input = screen.getByLabelText("Favicon");
    expect(input).toHaveAccessibleDescription("Optional icon");
  });
});
