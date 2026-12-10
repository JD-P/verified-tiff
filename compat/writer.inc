/* Bounded single-directory TIFF writer. Encoded payloads and the final scatter
 * plan use allocation-accounted Rust buffers. Identity blocks and bounded
 * scanlines can reach their prevalidated final offsets before directory
 * publication; only successful writes are advertised by the final metadata. */
int TIFFWriteCheck(TIFF *t,int tiles,const char *module){
  (void)module;if(!valid(t,__func__))return 0;
  if(!(t->flags&4)){fail(t,EINVAL,__func__,"handle is not writable");return 0;}
  if(!vt_write_check(t->state)){bridge_fail(t,__func__);return 0;}
  if(!!tiles!=TIFFIsTiled(t)){fail(t,EINVAL,__func__,"strip/tile layout mismatch");return 0;}return 1;
}
static int writer_bytes(TIFF *t,const uint8_t *p,size_t n,const char*name){
  size_t at=0;while(at<n){size_t want=n-at;
    if(t->write){tmsize_t got=t->write(t->client,(void*)(p+at),(tmsize_t)want);if(got<=0||(size_t)got>want){fail(t,EIO,name,"writer callback failed");return 0;}at+=(size_t)got;}
    else{ssize_t got=write(t->fd,p+at,want);if(got<0&&errno==EINTR)continue;if(got<=0||(size_t)got>want){fail(t,EIO,name,"file write failed");return 0;}at+=(size_t)got;}}
  return 1;
}
static int writer_at(TIFF*t,uint64_t off,const uint8_t*p,size_t n,const char*name){
  if(off>INT64_MAX||n>(uint64_t)INT64_MAX-off){fail(t,EFBIG,name,"writer offset overflow");return 0;}
  if(!t->writer_position_valid||t->writer_position!=off){
    if(t->write){if(!t->seek||t->seek(t->client,off,SEEK_SET)!=off){fail(t,EIO,name,"writer callback seek failed");return 0;}}
    else{if(t->fd<0){fail(t,ENOSYS,name,"no writer callback or file descriptor");return 0;}if(lseek(t->fd,(off_t)off,SEEK_SET)!=(off_t)off){fail(t,EIO,name,"file seek failed");return 0;}}
  }
  t->writer_position_valid=0;if(!writer_bytes(t,p,n,name))return 0;t->writer_position=off+n;t->writer_position_valid=1;return 1;
}
static int writer_publish(TIFF *t){
  /* A later pixel write must cross the bridge once to invalidate this plan. */
  t->writer_direct_count=0;
  size_t total=0,pieces=0;if(!vt_directory_plan(t->state,&total,&pieces)){bridge_fail(t,"TIFFWriteDirectory");return 0;}
  if(total>PTRDIFF_MAX){fail(t,EFBIG,"TIFFWriteDirectory","output size overflow");return 0;}
  if(!t->write&&t->fd<0){fail(t,ENOSYS,"TIFFWriteDirectory","no writer callback or file descriptor");return 0;}
  for(size_t i=0;i<pieces;i++){uint64_t off=0;const uint8_t*p=NULL;size_t n=0;
    if(!vt_directory_piece(t->state,i,&off,&p,&n)){bridge_fail(t,"TIFFWriteDirectory");return 0;}
    if(!n)continue;
    if(off>total||n>total-(size_t)off){fail(t,EIO,"TIFFWriteDirectory","invalid writer plan");return 0;}
    if(!p)continue; /* The validated direct-write piece is already published. */
    if(!writer_at(t,off,p,n,"TIFFWriteDirectory"))return 0;
  }
  if(!t->write&&ftruncate(t->fd,(off_t)total)){fail(t,EIO,"TIFFWriteDirectory","file truncate failed");return 0;}return 1;
}
int TIFFWriteDirectory(TIFF *t){
  if(!valid(t,__func__))return 0;
  if(!(t->flags&4)){fail(t,EINVAL,__func__,"handle is not writable");return 0;}
  if(!writer_publish(t))return 0;
  t->directory_written=1;return 1;
}
int TIFFFlush(TIFF *t){if(!valid(t,__func__))return 0;return (t->flags&4)&&!t->directory_written?TIFFWriteDirectory(t):1;}
int TIFFFlushData(TIFF *t){return TIFFFlush(t);}

static tmsize_t writer_segment(TIFF *t,uint32_t k,void *buf,tmsize_t n,int raw,int tiled,const char *name){
  if(!valid(t,name))return -1;
  if(n<0||(!buf&&n)){fail(t,EINVAL,name,"invalid source/size");return -1;}
  vt_image_geometry g;if(t->write_geometry_valid)g=t->write_geometry;else if(!image_geometry(t,&g,name))return -1;
  if((int)g.tiled!=tiled||k>=g.segments){fail(t,EINVAL,name,"invalid segment index/layout");return -1;}
  int direct=0,fresh=0;vt_writer_direct layout={0};
  if(t->writer_direct_count){
    if(k>=t->writer_direct_count){fail(t,EIO,name,"invalid cached writer layout");return -1;}
    if(t->writer_offsets[k+1]<t->writer_offsets[k]){fail(t,EIO,name,"invalid cached writer layout");return -1;}
    if((size_t)n==t->writer_offsets[k+1]-t->writer_offsets[k])direct=1;
    else if(!raw){fail(t,EINVAL,name,"encoded-write input does not match segment extent");return -1;}
  }else{
    direct=vt_write_direct(t->state,k,raw,(size_t)n,&layout);if(direct<0){bridge_fail(t,name);return -1;}
    if(direct){
      /* k < g.segments above and count == g.segments here establish k < count. */
      if(!layout.offsets||!layout.written||layout.count!=g.segments||layout.offsets[k+1]<layout.offsets[k]||layout.offsets[k+1]-layout.offsets[k]!=(size_t)n||layout.offsets[k]>UINT64_MAX-layout.base){fail(t,EIO,name,"invalid direct writer layout");return -1;}
      fresh=1;
    }
  }
  int64_t result;
  if(direct){const size_t*offsets=fresh?layout.offsets:t->writer_offsets;uint64_t base=fresh?layout.base:t->writer_base;uint8_t*written=fresh?layout.written:t->writer_written;
    if(offsets[k]>UINT64_MAX-base){fail(t,EIO,name,"invalid direct writer offset");return -1;}
    if(!writer_at(t,base+offsets[k],(const uint8_t*)buf,(size_t)n,name))return -1;
    written[k]=1;
    if(fresh){t->writer_base=layout.base;t->writer_offsets=layout.offsets;t->writer_written=layout.written;t->writer_direct_count=layout.count;}
    result=n;}
  else result=vt_write_segment(t->state,k,raw,(const uint8_t*)buf,(size_t)n);
  if(result<0){bridge_fail(t,name);return -1;}
  t->write_geometry=g;t->write_geometry_valid=1;
  if(tiled){uint64_t across=(g.width-1)/g.block_width+1,down=(g.height-1)/g.block_height+1;t->tile=k;t->row=(uint32_t)(((k/across)%down)*g.block_height);}
  else{uint64_t per=(g.height-1)/g.block_height+1;t->strip=k;t->row=(uint32_t)((k%per)*g.block_height);}
  t->directory_written=0;return (tmsize_t)result;
}
tmsize_t TIFFWriteEncodedStrip(TIFF *t,uint32_t k,void *buf,tmsize_t n){return writer_segment(t,k,buf,n,0,0,__func__);}
tmsize_t TIFFWriteRawStrip(TIFF *t,uint32_t k,void *buf,tmsize_t n){return writer_segment(t,k,buf,n,1,0,__func__);}
tmsize_t TIFFWriteEncodedTile(TIFF *t,uint32_t k,void *buf,tmsize_t n){
  tmsize_t size=TIFFTileSize(t);if(size<=0)return -1;
  if(n<1||n>size)n=size;
  return writer_segment(t,k,buf,n,0,1,__func__);
}
tmsize_t TIFFWriteRawTile(TIFF *t,uint32_t k,void *buf,tmsize_t n){return writer_segment(t,k,buf,n,1,1,__func__);}
int TIFFWriteScanline(TIFF *t,void *buf,uint32_t row,uint16_t sample){
  if(!valid(t,__func__))return -1;
  if(!(t->flags&4)){fail(t,EINVAL,__func__,"handle is not writable");return -1;}
  vt_image_geometry g;if(t->write_geometry_valid)g=t->write_geometry;else if(!image_geometry(t,&g,__func__))return -1;
  if(g.tiled){fail(t,EINVAL,__func__,"strip/tile layout mismatch");return -1;}
  tmsize_t n=t->writer_scanline_size_valid?t->writer_scanline_size:TIFFScanlineSize(t);if(n<=0||!buf){fail(t,EINVAL,__func__,"invalid scanline source/size");return -1;}
  uint32_t strip=UINT32_MAX;vt_writer_scanline direct={0};int mode=vt_write_scanline(t->state,row,sample,(const uint8_t*)buf,(size_t)n,&strip,&direct);if(!mode){bridge_fail(t,__func__);return -1;}
  if(mode==2){if(!direct.written||direct.slot>=direct.count){fail(t,EIO,__func__,"invalid direct scanline layout");return -1;}if(!writer_at(t,direct.offset,(const uint8_t*)buf,(size_t)n,__func__))return -1;direct.written[direct.slot]=1;}
  else if(mode!=1){fail(t,EIO,__func__,"invalid scanline writer mode");return -1;}
  t->write_geometry=g;t->write_geometry_valid=1;t->writer_scanline_size=n;t->writer_scanline_size_valid=1;
  t->row=row+1;t->strip=strip;t->directory_written=0;return 1;
}
tmsize_t TIFFWriteTile(TIFF *t,void *buf,uint32_t x,uint32_t y,uint32_t z,uint16_t sample){
  uint32_t tile=TIFFComputeTile(t,x,y,z,sample);if(tile==UINT32_MAX)return -1;
  tmsize_t n=TIFFTileSize(t);if(n<=0)return -1;return TIFFWriteEncodedTile(t,tile,buf,n);
}

int TIFFReadFromUserBuffer(TIFF *t,uint32_t k,void *input,tmsize_t n,void *output,tmsize_t wanted){
  if(!valid(t,__func__))return 0;
  if(n<0||wanted<0||(!input&&n)||(!output&&wanted)){fail(t,EINVAL,__func__,"invalid user buffer");return 0;}
  const uint8_t *p=vt_user_buffer(t->state,k,input,(size_t)n,(size_t)wanted);
  if(!p){bridge_fail(t,__func__);return 0;}
  if(wanted&&!vt_commit(output,(size_t)wanted,0,p,(size_t)wanted)){bridge_fail(t,__func__);return 0;}
  return 1;
}
