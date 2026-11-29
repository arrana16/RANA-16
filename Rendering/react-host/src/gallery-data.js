import albumPlaces from './gallery-places.json';

const galleryAssets = `${import.meta.env.BASE_URL}assets/gallery/`;

// Positions represent the destination rather than the precise photo coordinates.
export const places = albumPlaces.map(place => ({
  ...place,
  photos: place.photos.map(filename => `${galleryAssets}${filename}`),
}));
