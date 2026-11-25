import { expect, test } from "bun:test";
import {
  decodeMenuQuitReply,
  encodeMenuQuitReply,
  validateMenuQuitReplyForRequest,
  validateMenuQuitQueryReply,
  type MenuQuitReply,
  type MenuQuitOperation,
} from "./runtime-process.generated.ts";

const retire = { variant: "RetireUnadmitted", sequence: 2n } as const;
const query = {
  variant: "Query",
  sequence: 2n,
  receipt_kind: { variant: "RetireUnadmitted" },
} as const;

for (const outcome of ["Canceled", "Retained", "RetiredUnadmitted"] as const) {
  test("duplicate H retains true settlement outcome: " + outcome, () => {
    const reply: MenuQuitReply = {
      sequence: 2n,
      native_intent: null,
      phase: { variant: "Settled", outcome: { variant: outcome } },
      receipt: { variant: "Settled", outcome: { variant: outcome } },
    };
    const decoded = decodeMenuQuitReply(encodeMenuQuitReply(reply));
    expect(decoded).toEqual(reply);
    expect(() =>
      validateMenuQuitReplyForRequest(retire, decoded),
    ).not.toThrow();
    expect(() =>
      validateMenuQuitQueryReply(retire, query, decoded),
    ).not.toThrow();
    expect(decoded.receipt.variant).toBe("Settled");
    if (outcome !== "RetiredUnadmitted") {
      // A duplicate of H cannot be relabeled as unadmitted when it was admitted.
      expect(() =>
        encodeMenuQuitReply({
          ...reply,
          receipt: { variant: "RetiredUnadmitted" },
        }),
      ).toThrow("KELD-IPC-003");
    }
  });
}
test("wrong sequence and Settle mismatch still refuse", () => {
  const reply: MenuQuitReply = {
    sequence: 2n,
    native_intent: null,
    phase: { variant: "Settled", outcome: { variant: "Canceled" } },
    receipt: { variant: "Settled", outcome: { variant: "Canceled" } },
  };
  expect(() =>
    validateMenuQuitReplyForRequest({ ...retire, sequence: 3n }, reply),
  ).toThrow("KELD-IPC-003");
  expect(() =>
    validateMenuQuitReplyForRequest(
      { variant: "Settle", sequence: 2n, outcome: { variant: "Retained" } },
      reply,
    ),
  ).toThrow("KELD-IPC-003");
  expect(() =>
    validateMenuQuitQueryReply(
      retire,
      { ...query, receipt_kind: { variant: "Settle" } },
      reply,
    ),
  ).toThrow("KELD-IPC-003");
});
