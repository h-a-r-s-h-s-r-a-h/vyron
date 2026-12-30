/**
 * Terminal output as plain text: colours are removed, and a line that was written over (progress
 * bars) shows only its last state.
 */
export function plainText(output: string): string {
  return (
    output
      // eslint-disable-next-line no-control-regex
      .replace(/\x1b(?:\[[0-?]*[ -/]*[@-~]|\][^\x07\x1b]*(?:\x07|\x1b\\)|[ -/]*[0-~])/g, '')
      .split('\n')
      .map((line) => {
        const parts = line.replace(/\r+$/, '').split('\r');
        return parts.findLast((part) => part.trim() !== '') ?? '';
      })
      .join('\n')
      .trim()
  );
}
