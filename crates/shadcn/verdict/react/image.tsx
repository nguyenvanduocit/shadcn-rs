import { getImageProps } from "next/image"
import type { ImageProps } from "next/image"

// Vite serves the example without a Next image optimization endpoint.
export default function Image(props: ImageProps) {
  const src = props.src === "https://avatar.vercel.sh/shadcn1" ? "/.photos/react-aspect-ratio.png" : props.src
  const image = getImageProps({ ...props, src, unoptimized: true })
  return <img {...image.props} />
}
