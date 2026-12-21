/** A sentence with the dictation key in it as a key cap: "Tap {key} anywhere to start". */
export function KeyHint({ text, keyName }: { text: string; keyName: string }) {
  const [before, after] = text.split('{key}');
  return (
    <>
      {before}
      <kbd className="kbd">{keyName}</kbd>
      {after}
    </>
  );
}
