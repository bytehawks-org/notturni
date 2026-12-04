import { fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";

import { ImageEditor, type ImageEditorProps } from "@/components/media/ImageEditor";
import { ApiClientError, api } from "@/lib/api";
import { renderWithIntl } from "@/test/render";

// jsdom has no modal dialog and no canvas: minimal stubs.
const proto = HTMLDialogElement.prototype;
const original = { showModal: proto.showModal, close: proto.close };
beforeAll(() => {
  proto.showModal = function (this: HTMLDialogElement) {
    this.open = true;
  };
  proto.close = function (this: HTMLDialogElement) {
    this.open = false;
  };
});
afterAll(() => Object.assign(proto, original));

function setup(over: Partial<ImageEditorProps> = {}) {
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
  const props: ImageEditorProps = {
    src: "https://example.com/a.png",
    alt: "A",
    onSave: vi.fn(async () => undefined),
    onClose: vi.fn(),
    ...over,
  };
  renderWithIntl(<ImageEditor {...props} />);
  return props;
}

/** Simulates the load of a 200x100 source image. */
function load() {
  const image = screen.getByTestId("editor-source");
  Object.defineProperties(image, { naturalWidth: { value: 200 }, naturalHeight: { value: 100 } });
  fireEvent.load(image);
}

const save = () => screen.getByRole("button", { name: "Save copy" });

describe("ImageEditor", () => {
  it("never sets crossOrigin and disables saving until an operation changes the image", () => {
    setup();
    expect(screen.getByTestId("editor-source")).not.toHaveAttribute("crossorigin");
    expect(screen.getByRole("button", { name: "Rotate right" })).toBeDisabled();
    load();
    expect(save()).toBeDisabled();
  });

  it("sends rotation and flip, then closes", async () => {
    const props = setup();
    load();
    await userEvent.click(screen.getByRole("button", { name: "Rotate right" }));
    await userEvent.click(screen.getByRole("button", { name: "Flip horizontally" }));
    await userEvent.click(save());
    expect(props.onSave).toHaveBeenCalledWith({ rotate: 90, flip_horizontal: true });
    await waitFor(() => expect(props.onClose).toHaveBeenCalled());
  });

  it("sends a preset crop as fractions of the rotated image, with use_as_cover", async () => {
    const props = setup({ useAsCover: true });
    load();
    await userEvent.click(screen.getByRole("button", { name: "1:1" }));
    await userEvent.click(save());
    expect(props.onSave).toHaveBeenCalledWith({ crop: { x: 0.275, y: 0.05, width: 0.45, height: 0.9 }, use_as_cover: true });
  });

  it("drops the crop with No crop", async () => {
    setup();
    load();
    await userEvent.click(screen.getByRole("button", { name: "Free" }));
    expect(save()).toBeEnabled();
    await userEvent.click(screen.getByRole("button", { name: "No crop" }));
    expect(save()).toBeDisabled();
  });

  it("shows the API message and stays open", async () => {
    const props = setup({ onSave: vi.fn(async () => Promise.reject(new ApiClientError(400, "GIF not editable"))) });
    load();
    await userEvent.click(screen.getByRole("button", { name: "Rotate left" }));
    await userEvent.click(save());
    expect(await screen.findByText("GIF not editable")).toBeInTheDocument();
    expect(props.onClose).not.toHaveBeenCalled();
    expect(save()).toBeEnabled();
  });

  it("closes on Escape and reports a load failure", () => {
    const props = setup();
    fireEvent.error(screen.getByTestId("editor-source"));
    expect(screen.getByText("The image cannot be loaded.")).toBeInTheDocument();
    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
    expect(props.onClose).toHaveBeenCalled();
  });
});

describe("api.blogs.editMedia", () => {
  it("posts the JSON body to the edit route", async () => {
    const fetchMock = vi.fn<typeof fetch>(
      async () => new Response("{}", { status: 201, headers: { "content-type": "application/json" } }),
    );
    vi.stubGlobal("fetch", fetchMock);
    await api.blogs.editMedia("tok", "foo", "m1", { rotate: 180 });
    const [url, init] = fetchMock.mock.calls[0];
    expect(String(url)).toMatch(/\/api\/v1\/blogs\/foo\/media\/m1\/edit$/);
    expect(init).toMatchObject({ method: "POST", body: '{"rotate":180}' });
    vi.unstubAllGlobals();
  });
});
