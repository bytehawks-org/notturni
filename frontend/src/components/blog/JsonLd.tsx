/** Schema.org structured data (JSON-LD) in an inline `<script type="application/ld+json">`.
 * Crawlers read it, and readers do not see it. `<` is escaped for safety. The payload
 * holds author-written text (title, excerpt), never HTML. The escape still prevents
 * an early closing of the tag if the text contains `</script>`. */
export function JsonLd({ data }: { data: Record<string, unknown> }) {
  const json = JSON.stringify(data).replace(/</g, "\\u003c");
  return <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: json }} />;
}
