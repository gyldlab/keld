import type {
  CompatControlEvent,
  ConsumerDisposition,
} from "@keld/kipc/compat-control";

export type CompatConsumer = (
  event: CompatControlEvent,
  current: () => boolean,
) => ConsumerDisposition;

/** One bounded decoded ring fact, including its endpoint-only consumer outcome. */
export interface CompatFact {
  disposition: ConsumerDisposition | undefined;
  readonly event: CompatControlEvent;
  released: boolean;
}
