import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";

import { ApiContext } from "@/ipc/api-context";
import { fakeApi } from "@/test/fake-api";

import { AboutScreen } from "./AboutScreen";

describe("AboutScreen third-party licences", () => {
  it("keeps the licences hidden until asked, then shows them and can hide them again", async () => {
    render(
      <ApiContext.Provider value={fakeApi()}>
        <AboutScreen />
      </ApiContext.Provider>,
    );
    expect(screen.queryByLabelText("Third-party licences")).toBeNull();

    await userEvent.click(screen.getByRole("button", { name: "Third-party licences" }));
    expect(await screen.findByText(/Third-party software in mfa-provider/)).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Hide third-party licences" }));
    expect(screen.queryByLabelText("Third-party licences")).toBeNull();
  });
});
