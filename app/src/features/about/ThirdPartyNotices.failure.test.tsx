import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { ApiContext } from "@/ipc/api-context";
import { fakeApi } from "@/test/fake-api";

import { ThirdPartyNotices } from "./ThirdPartyNotices";

describe("ThirdPartyNotices when the text cannot be loaded", () => {
  it("says so instead of loading for ever", async () => {
    const api = fakeApi({ thirdPartyNotices: vi.fn().mockRejectedValue(new Error("no answer")) });
    render(
      <ApiContext.Provider value={api}>
        <ThirdPartyNotices />
      </ApiContext.Provider>,
    );
    expect(await screen.findByText(/could not be loaded/)).toBeInTheDocument();
  });
});
