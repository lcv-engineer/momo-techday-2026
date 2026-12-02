/* eslint-disable @next/next/no-img-element -- ảnh Wikimedia Commons, không qua bộ tối ưu ảnh của Next. */
import { SightMedia as Media } from "@/lib/api";

/** Link Google Maps của điểm: review thật, luôn mới (quyết định 03/12: không lưu, không giả lập review). */
export const mapsUrl = (name: string, destination: string) =>
  `https://www.google.com/maps/search/?api=1&query=${encodeURIComponent(`${name.replace(/\s*\(.*\)$/, "")}, ${destination}`)}`;

/** Ảnh nhỏ cho danh sách chọn địa điểm. */
export function SightThumb({
  media,
  name,
}: {
  media?: Media | null;
  name: string;
}) {
  if (!media?.image)
    return (
      <span
        className="h-11 w-14 shrink-0 rounded-md bg-neutral-100"
        aria-hidden
      />
    );
  return (
    <img
      src={media.image}
      alt={name}
      loading="lazy"
      className="h-11 w-14 shrink-0 rounded-md object-cover"
    />
  );
}

/** Ảnh lớn + giới thiệu có nguồn + nút xem review, như trang du lịch. */
export function SightCard({
  media,
  name,
  destination,
}: {
  media?: Media | null;
  name: string;
  destination: string;
}) {
  return (
    <div className="space-y-1">
      {media?.image && (
        <figure className="overflow-hidden rounded-lg">
          <img
            src={media.image}
            alt={name}
            loading="lazy"
            className="aspect-[16/9] w-full object-cover"
          />
          <figcaption className="truncate bg-neutral-50 px-2 py-0.5 text-[10px] text-neutral-500">
            Ảnh:{" "}
            <a
              href={media.image_page}
              target="_blank"
              rel="noreferrer"
              className="underline"
            >
              {media.credit || "Wikimedia Commons"}
            </a>
            {media.license && ` · ${media.license}`}
          </figcaption>
        </figure>
      )}
      {media?.blurb && (
        <p className="text-[11px] leading-snug text-neutral-700">
          {media.blurb}{" "}
          {media.info_url && (
            <a
              href={media.info_url}
              target="_blank"
              rel="noreferrer"
              className="text-neutral-400 underline"
            >
              (Wikipedia)
            </a>
          )}
        </p>
      )}
      <a
        href={mapsUrl(name, destination)}
        target="_blank"
        rel="noreferrer"
        className="inline-block text-[11px] font-medium text-brand-700"
      >
        Xem review trên Google Maps ›
      </a>
    </div>
  );
}
