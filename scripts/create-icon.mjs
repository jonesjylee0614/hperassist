import sharp from 'sharp';
import fs from 'fs';
import path from 'path';

// 创建一个简单的渐变色图标
const size = 256;
const svg = `
<svg width="${size}" height="${size}" xmlns="http://www.w3.org/2000/svg">
  <defs>
    <linearGradient id="grad" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" style="stop-color:#5a6cf2;stop-opacity:1" />
      <stop offset="100%" style="stop-color:#3538cb;stop-opacity:1" />
    </linearGradient>
  </defs>
  <rect x="20" y="20" width="${size-40}" height="${size-40}" rx="40" fill="url(#grad)"/>
  <text x="50%" y="55%" dominant-baseline="middle" text-anchor="middle" 
        font-family="Arial, sans-serif" font-size="120" font-weight="bold" fill="white">
    H
  </text>
</svg>
`;

const iconsDir = './src-tauri/icons';

async function main() {
  // 创建 PNG
  await sharp(Buffer.from(svg))
    .resize(256, 256)
    .png()
    .toFile(path.join(iconsDir, 'icon.png'));
  
  console.log('Created icon.png');

  // 创建 32x32 PNG
  await sharp(Buffer.from(svg))
    .resize(32, 32)
    .png()
    .toFile(path.join(iconsDir, '32x32.png'));
  
  console.log('Created 32x32.png');

  // 创建 128x128 PNG  
  await sharp(Buffer.from(svg))
    .resize(128, 128)
    .png()
    .toFile(path.join(iconsDir, '128x128.png'));
  
  console.log('Created 128x128.png');

  // 创建 ICO 文件 (使用 PNG 作为替代，Tauri 2.0 支持 PNG)
  // 实际上需要使用 png-to-ico 等工具
  // 这里我们创建一个脚本来通知用户
  
  // 使用 sharp 创建一个小的 favicon-style 图标
  const icoBuffer = await sharp(Buffer.from(svg))
    .resize(256, 256)
    .png()
    .toBuffer();
  
  // 简单的 ICO 头部 + PNG 数据
  // ICO format: header + directory entry + image data
  const icoHeader = Buffer.alloc(6);
  icoHeader.writeUInt16LE(0, 0);      // Reserved
  icoHeader.writeUInt16LE(1, 2);      // Type: 1 = ICO
  icoHeader.writeUInt16LE(1, 4);      // Number of images

  const dirEntry = Buffer.alloc(16);
  dirEntry.writeUInt8(0, 0);          // Width (0 = 256)
  dirEntry.writeUInt8(0, 1);          // Height (0 = 256)
  dirEntry.writeUInt8(0, 2);          // Color palette
  dirEntry.writeUInt8(0, 3);          // Reserved
  dirEntry.writeUInt16LE(1, 4);       // Color planes
  dirEntry.writeUInt16LE(32, 6);      // Bits per pixel
  dirEntry.writeUInt32LE(icoBuffer.length, 8);  // Image size
  dirEntry.writeUInt32LE(22, 12);     // Image offset (6 + 16 = 22)

  const icoFile = Buffer.concat([icoHeader, dirEntry, icoBuffer]);
  fs.writeFileSync(path.join(iconsDir, 'icon.ico'), icoFile);
  
  console.log('Created icon.ico');
  console.log('All icons created successfully!');
}

main().catch(console.error);

