import { Notice } from "@/components/notice";
export function Problem({ text }: { text: string | null }) {
  return (
    text && (
      <Notice tone="error">
        {text}
      </Notice>
    )
  );
}
