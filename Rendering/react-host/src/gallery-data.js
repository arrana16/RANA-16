const assets = `${import.meta.env.BASE_URL}assets/`;

// Coordinates are percentages on the equirectangular artwork. Images may be local paths or R2 URLs.
export const places = [
  { id: 'toronto', name: 'Toronto', country: 'Canada', region: 'North America', x: 27.9, y: 27.6, photo: `${assets}toronto.png`, caption: 'Harbour at blue hour', note: 'Harbour light, glass towers and slow walks along the waterfront.' },
  { id: 'atlanta', name: 'Atlanta', country: 'USA', region: 'North America', x: 26.5, y: 34.2, photo: `${assets}atlanta.png`, caption: 'A warm evening in the city', note: 'A city of trees, neighbourhoods and new ideas.' },
  { id: 'lahore', name: 'Lahore', country: 'Pakistan', region: 'Asia', x: 70.7, y: 35.7, photo: `${assets}lahore.png`, caption: 'An afternoon in Lahore', note: 'Old streets, familiar stories and beautiful architecture.' },
  { id: 'tokyo', name: 'Tokyo', country: 'Japan', region: 'Asia', x: 88.8, y: 32.9, photo: `${assets}tokyo.png`, caption: 'The city after dark', note: 'A little colour and energy around every corner.' },
];
