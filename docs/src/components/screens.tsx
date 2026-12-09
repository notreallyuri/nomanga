import Image from "next/image";
import extensionsScreen from "@/screens/extensions.webp";

export function ExtensionsPreview() {
  return (
    <figure className="my-6">
      <div className="panel overflow-hidden">
        <Image
          alt="The Extensions settings screen with repositories and installed sources"
          className="w-full"
          src={extensionsScreen}
        />
      </div>
      <figcaption className="mt-2.5 text-muted text-sm">
        Settings → Extensions, with a repository catalog loaded.
      </figcaption>
    </figure>
  );
}
