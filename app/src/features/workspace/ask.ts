/** A question before something is changed. The tab shows it. */
export interface Question {
  title: string;
  message: string;
  confirmLabel: string;
  destructive?: boolean;
  option?: string;
  /** What has to be typed on a production server. */
  name?: string;
  run: (option: boolean) => void;
}
export type Ask = (question: Question) => void;
